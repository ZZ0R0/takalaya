//! L'écrivain de fichier de `save` (D136) : rkyv sérialise dans des tampons de `CHUNK` octets, un fil à part les écrit dans le
//! fichier pendant que la sérialisation continue.
//!
//! Le défaut corrigé : jusqu'à D136, `save` écrivait par un `BufWriter` de 1 Mio dans le fil de la sérialisation ; chaque appel
//! `write` du système (1 Mio, la copie dans le cache de pages du noyau, l'allocation des pages d'un tmpfs) arrêtait la sérialisation.
//! Mesuré sur la base à moyeux (204,9 Mo, `/dev/shm`) : `save` 435 ms, la sérialisation seule en mémoire 345 ms.
//! Les octets ne changent pas : l'écrivain reçoit les mêmes octets, dans le même ordre, aux mêmes positions ; il ne fait que les
//! découper autrement avant de les passer au fichier.
use rkyv::rancor::{ResultExt, Source};
use rkyv::ser::{Positional, Writer};
use std::fs::File;
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;

/// La taille d'un tampon : 4 Mio. Au plus `IN_FLIGHT` + 2 tampons existent à la fois (celui qu'on remplit, ceux qui attendent,
/// celui que le fil écrit) : 16 Mio, contre 1 Mio pour le `BufWriter` d'avant — rien à côté d'une base de 200 Mo.
const CHUNK: usize = 4 << 20;

/// Le nombre de tampons pleins qui peuvent attendre le fil d'écriture : au-delà, la sérialisation attend (la mémoire reste bornée).
const IN_FLIGHT: usize = 2;

/// FileWriter — À quoi ça sert : le `Writer` de rkyv que `save` passe à `to_bytes_in` : les octets vont dans un tampon, un tampon
/// plein part au fil d'écriture (`spawn_file_thread`), un tampon vide revient pour être rempli à nouveau.
/// Exemple : `let writer = FileWriter::new(File::create(path)?)` ; `to_bytes_in(&base, writer)?.finish()?` ; le fichier a les mêmes
/// octets qu'avec `IoWriter::new(BufWriter::new(file))`.
/// Ce qu'elle fait : `write` copie dans le tampon courant (le chemin court, sans appel au système) ; quand il est plein, `flush_full`
/// l'envoie et prend un tampon revenu (ou en alloue un) ; `finish` envoie le dernier, ferme le canal, attend le fil et rend son erreur
/// éventuelle.
pub struct FileWriter {
    chunk: usize,
    buffer: Vec<u8>,
    pos: usize,
    full: Option<SyncSender<Vec<u8>>>,
    empty: Receiver<Vec<u8>>,
    thread: Option<JoinHandle<io::Result<()>>>,
}

/// spawn_file_thread — À quoi ça sert : le fil qui écrit les tampons pleins dans le fichier, dans l'ordre où ils arrivent.
/// Exemple : trois tampons de 4 Mio envoyés → 12 Mio écrits, puis les trois tampons vidés reviennent par `empty`.
/// Ce qu'elle fait : pour chaque tampon reçu, `write_all` ; le vide et le renvoie (sans erreur si `FileWriter` est déjà parti) ; à la
/// fermeture du canal, `flush` ; à la première erreur, s'arrête et la rend (`finish` la lit par `join`).
fn spawn_file_thread(mut file: File, full: Receiver<Vec<u8>>, empty: std::sync::mpsc::Sender<Vec<u8>>) -> JoinHandle<io::Result<()>> {
    std::thread::Builder::new()
        .name("takalaya-save".to_string())
        .spawn(move || {
            for mut buffer in full {
                file.write_all(&buffer)?;
                buffer.clear();
                let _ = empty.send(buffer);
            }
            file.flush()
        })
        .expect("le fil d'écriture de save n'a pas pu être lancé")
}

impl FileWriter {
    /// new — À quoi ça sert : un écrivain neuf sur un fichier ouvert en écriture, position 0.
    /// Exemple : `FileWriter::new(File::create("/tmp/base.rkyv")?)`. Ce qu'elle fait : crée les deux canaux et le fil.
    pub fn new(file: File) -> FileWriter {
        FileWriter::with_chunk(file, CHUNK)
    }

    /// with_chunk — À quoi ça sert : `new` avec des tampons de `chunk` octets (au moins 1) : les tests coupent le flux en morceaux de
    /// 1 ou 7 octets pour passer par tous les chemins de `write_spilling`. Exemple : `FileWriter::with_chunk(file, 7)`.
    pub fn with_chunk(file: File, chunk: usize) -> FileWriter {
        let chunk = chunk.max(1);
        let (full_sender, full_receiver) = sync_channel::<Vec<u8>>(IN_FLIGHT);
        let (empty_sender, empty_receiver) = channel::<Vec<u8>>();
        let thread = spawn_file_thread(file, full_receiver, empty_sender);
        FileWriter { chunk, buffer: Vec::with_capacity(chunk), pos: 0, full: Some(full_sender), empty: empty_receiver, thread: Some(thread) }
    }

    /// write_bytes — À quoi ça sert : ajouter des octets à la suite du fichier.
    /// Exemple : `write_bytes(&[1, 2, 3])` ; `pos()` augmente de 3. Ce qu'elle fait : la copie dans le tampon s'il a la place ; sinon
    /// `write_spilling` (le tampon est rempli, envoyé, et la suite va dans le suivant).
    #[inline]
    fn write_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() <= self.chunk - self.buffer.len() {
            self.buffer.extend_from_slice(bytes);
        } else {
            self.write_spilling(bytes)?;
        }
        self.pos += bytes.len();
        Ok(())
    }

    /// write_spilling — Ce qu'elle fait : remplit le tampon courant avec le début de `bytes`, l'envoie, recommence avec la suite
    /// (une suite de plus de `chunk` octets, une grande table copiée d'un bloc, traverse plusieurs tampons).
    #[cold]
    fn write_spilling(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            let room = self.chunk - self.buffer.len();
            let (head, tail) = bytes.split_at(room.min(bytes.len()));
            self.buffer.extend_from_slice(head);
            bytes = tail;
            if self.buffer.len() == self.chunk {
                self.flush_full()?;
            }
        }
        Ok(())
    }

    /// flush_full — Ce qu'elle fait : envoie le tampon courant au fil, prend un tampon revenu (ou en alloue un neuf) ; si le fil s'est
    /// arrêté sur une erreur, l'attend et rend cette erreur.
    fn flush_full(&mut self) -> io::Result<()> {
        let chunk = self.chunk;
        let replacement = self.empty.try_recv().unwrap_or_else(|_| Vec::with_capacity(chunk));
        let buffer = std::mem::replace(&mut self.buffer, replacement);
        let sent = self.full.as_ref().map(|sender| sender.send(buffer).is_ok()).unwrap_or(false);
        if !sent {
            return Err(self.join().err().unwrap_or_else(|| io::Error::other("le fil d'écriture de save s'est arrêté")));
        }
        Ok(())
    }

    /// join — Ce qu'elle fait : ferme le canal des tampons pleins et attend le fil ; rend son résultat (une panique devient une erreur).
    fn join(&mut self) -> io::Result<()> {
        self.full = None;
        match self.thread.take() {
            Some(thread) => thread.join().unwrap_or_else(|_| Err(io::Error::other("le fil d'écriture de save a paniqué"))),
            None => Ok(()),
        }
    }

    /// finish — À quoi ça sert : terminer le fichier : le dernier tampon écrit, le fil attendu.
    /// Exemple : `to_bytes_in(&base, FileWriter::new(file))?.finish()?`. Ce qu'elle fait : envoie le tampon courant s'il n'est pas vide,
    /// puis `join` ; rend la première erreur d'écriture.
    pub fn finish(mut self) -> io::Result<()> {
        if !self.buffer.is_empty() {
            let buffer = std::mem::take(&mut self.buffer);
            let sent = self.full.as_ref().map(|sender| sender.send(buffer).is_ok()).unwrap_or(false);
            if !sent {
                return Err(self.join().err().unwrap_or_else(|| io::Error::other("le fil d'écriture de save s'est arrêté")));
            }
        }
        self.join()
    }
}

impl Drop for FileWriter {
    /// drop — Ce qu'elle fait : si `finish` n'a pas été appelée (une erreur de sérialisation), ferme le canal et attend le fil, pour
    /// qu'aucun fil ne survive à `save`.
    fn drop(&mut self) {
        let _ = self.join();
    }
}

impl Positional for FileWriter {
    fn pos(&self) -> usize {
        self.pos
    }
}

impl<E: Source> Writer<E> for FileWriter {
    #[inline]
    fn write(&mut self, bytes: &[u8]) -> Result<(), E> {
        self.write_bytes(bytes).into_error()
    }
}

#[cfg(test)]
mod tests {
    use super::FileWriter;
    use crate::Takalaya;

    /// small_base — Ce qu'elle fait : une petite base (des notions, des événements, un nombre) : de quoi remplir plusieurs tables.
    fn small_base() -> Takalaya {
        let mut t = Takalaya::new("en", crate::Families { structure: 0, stats: 1, nature: 2, derived: 3 });
        let agent = t.role("agent").unwrap();
        let patient = t.role("patient").unwrap();
        let verbs: Vec<_> = (0..20).map(|index| t.intern(&format!("verb{index}")).unwrap()).collect();
        let entities: Vec<_> = (0..300).map(|index| t.intern(&format!("entity{index}")).unwrap()).collect();
        for index in 0..600usize {
            t.event(verbs[index % 20], &[(agent, entities[index % 300]), (patient, entities[(index * 7 + 1) % 300])]).unwrap();
        }
        t
    }

    /// FW.1 — les octets écrits par `FileWriter`, en tampons de 1, 7, 4 096 octets et de la taille par défaut, sont ceux de
    /// `rkyv::to_bytes` (la sérialisation en mémoire) ; `save` écrit les mêmes.
    #[test]
    fn file_writer_writes_the_bytes_of_to_bytes() {
        let t = small_base();
        let expected = rkyv::to_bytes::<rkyv::rancor::Error>(&t).unwrap();
        let folder = std::env::temp_dir().join(format!("takalaya_fw1_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for chunk in [1usize, 7, 4096, super::CHUNK] {
            let path = folder.join(format!("{chunk}.rkyv"));
            let writer = FileWriter::with_chunk(std::fs::File::create(&path).unwrap(), chunk);
            rkyv::api::high::to_bytes_in::<_, rkyv::rancor::Error>(&t, writer).unwrap().finish().unwrap();
            assert!(std::fs::read(&path).unwrap() == expected.as_slice(), "tampons de {chunk} octets : d'autres octets");
        }
        let path = folder.join("save.rkyv");
        t.save(&path).unwrap();
        assert!(std::fs::read(&path).unwrap() == expected.as_slice());
        std::fs::remove_dir_all(&folder).ok();
    }

    /// FW.2 — une erreur d'écriture du fil (`/dev/full` : plus de place) revient par `save` en `Err(Io)`, sans panique ni fil laissé.
    #[test]
    fn file_writer_reports_a_write_error() {
        let full = std::path::Path::new("/dev/full");
        if !full.exists() {
            return;
        }
        match small_base().save(full) {
            Err(crate::TakalayaError::Io(_)) => {}
            other => panic!("attendu Err(Io), rendu {:?}", other.err()),
        }
    }
}
