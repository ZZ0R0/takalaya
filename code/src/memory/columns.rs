use super::*;



impl Memory {
    // dans impl Memory
    /// set_numeric — À quoi ça sert : ranger la valeur d'une notion-nombre, à côté du graphe.
    /// Exemple : `set_numeric(71, 20.0)`, où 71 est la notion « 20 » ; puis `numeric(71)` rend `Some(20.0)`.
    /// Ce qu'elle fait : `self.numbers.insert(node_id, value);` — une seconde valeur remplace la première.
    pub fn set_numeric(&mut self, node_id: NodeId, value: f64) {
        self.numbers.insert(node_id, value);
    }

    // dans impl Memory
    /// numeric — À quoi ça sert : relire la valeur d'une notion-nombre.
    /// Exemple : `numeric(71)` rend `Some(20.0)` ; sur l'id de « chat », rien.
    /// Ce qu'elle fait : rend `self.numbers.get(&node_id).copied()` (`copied` : un `f64` se copie, on ne rend pas de référence).
    pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.numbers.get(&node_id).copied()
    }

    // dans impl Memory
    /// add_trait — À quoi ça sert : compter une observation de plus d'un trait, pour une notion, dans une langue.
    /// Exemple : « chat » (56), langue 1, trait 3 : dix fois la catégorie 1 (pluriel), trois fois la catégorie 0 (singulier) ;
    /// `traits(56, 1, 3)` rend alors `{1: 10, 0: 3}`.
    /// Ce qu'elle fait : prend l'histogramme de la clé (notion, langue, trait), créé vide s'il manque (`entry(…).or_default()`) ;
    /// y ajoute 1 à la catégorie, créée à 0 si elle manque (`entry(category).or_insert(0)`, puis `+= 1`).
    pub fn add_trait(&mut self, node_id: NodeId, lang_id: u16, trait_id: u8, category: u8) {
        let histogram = self.traits.entry((node_id, lang_id, trait_id)).or_default();
        *histogram.entry(category).or_insert(0) += 1;
    }

    // dans impl Memory
    /// traits — À quoi ça sert : relire l'histogramme d'un trait.
    /// Exemple : `traits(56, 1, 3)` rend `Some({1: 10, 0: 3})` ; `traits(56, 1, 4)` rend rien (jamais observé).
    /// Ce qu'elle fait : rend `self.traits.get(&(node_id, lang_id, trait_id))`.
    pub fn traits(&self, node_id: NodeId, lang_id: u16, trait_id: u8) -> Option<&FxHashMap<u8, Count>> {
        self.traits.get(&(node_id, lang_id, trait_id))
    }

    // dans impl Memory
    /// mark_seen — À quoi ça sert : noter qu'un composé a été lu ce jour-là.
    /// Exemple : `mark_seen(old, 1000)` puis `seen(old)` rend `Some((1000, 1000))` ; après `mark_seen(old, 1200)` puis
    /// `mark_seen(old, 900)`, `Some((900, 1200))`.
    /// Ce qu'elle fait : prend l'entrée du composé, créée à `(day, day)` si elle manque (`or_insert`) ; abaisse le premier jour
    /// au minimum des deux (`min`), élève le dernier au maximum (`max`). Les extrema survivent au désordre des arrivées.
    pub fn mark_seen(&mut self, compound_node_id: NodeId, day: u32) {
        let entry = self.seen.entry(compound_node_id).or_insert((day, day));
        entry.0 = entry.0.min(day);
        entry.1 = entry.1.max(day);
    }

    // dans impl Memory
    /// seen — À quoi ça sert : relire (premier jour, dernier jour).
    /// Exemple : `seen(old)` rend `Some((1000, 1000))` ; un composé jamais marqué rend rien.
    /// Ce qu'elle fait : rend `self.seen.get(&compound_node_id).copied()`.
    pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
        self.seen.get(&compound_node_id).copied()
    }

    // dans impl Memory
    /// add_provenance — À quoi ça sert : noter qu'un composé a été lu dans un document, huit documents au plus.
    /// Exemple : vingt documents différents ; `provenance(old)` en garde les huit premiers. Un même document deux fois
    /// n'occupe qu'une place.
    /// Ce qu'elle fait : prend la liste du composé, créée vide si elle manque ; si elle a moins de huit entrées et ne
    /// contient pas déjà le document, l'ajoute (`push`). Coût au plus huit comparaisons par insertion.
    pub fn add_provenance(&mut self, compound_node_id: NodeId, document_node_id: u32) {
        let documents = self.provenance.entry(compound_node_id).or_default();
        if documents.len() < 8 && !documents.contains(&document_node_id) {
            documents.push(document_node_id);
        }
    }

    // dans impl Memory
    /// provenance — À quoi ça sert : relire les documents où un composé a été lu.
    /// Exemple : `provenance(old)` rend la liste en tranche ; un composé sans entrée rend une tranche vide.
    /// Ce qu'elle fait : rend la liste en tranche (`as_slice`), ou une tranche vide si le composé n'a pas d'entrée.
    pub fn provenance(&self, compound_node_id: NodeId) -> &[u32] {
        self.provenance.get(&compound_node_id).map_or(&[], Vec::as_slice)
    }

    // dans impl Memory
    /// weight_recent — À quoi ça sert : un poids qui décroît avec le temps, calculé à la lecture ; le compte reste entier.
    /// Exemple : avec une demi-vie de 365 jours, un compte de 200 lu il y a 100 jours vaut ≈ 165.
    /// Ce qu'elle fait : 1. le compte via `compound_count`, converti en `f32` ; 2. son dernier jour via `seen` ;
    /// 3. `compte × 2^(−(now − dernier) / demi-vie)`, l'écart borné à 0 par `saturating_sub` ; une demi-vie nulle rend
    /// rien (proposition retenue : pas de division par zéro).
    pub fn weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32> {
        if half_life_days == 0 {
            return None;
        }
        let count = self.compound_count(compound_node_id)?;
        let last_day = self.seen(compound_node_id)?.1;
        let age = now_day.saturating_sub(last_day) as f32;
        Some(count as f32 * 2f32.powf(-age / half_life_days as f32))
    }

    // dans impl Memory
    /// set_surface — À quoi ça sert : garder le texte d'origine d'un composé, par langue.
    /// Exemple : `set_surface(e, 1, "Rust is fast")` puis `set_surface(e, 1, "Rust is quick")` : `surface(e, 1)` rend « Rust is fast ».
    /// Ce qu'elle fait : insère `Box::from(text)` sous la clé (composé, langue) seulement si elle est absente
    /// (`entry(…).or_insert_with(…)`) : la première surface gagne.
    pub fn set_surface(&mut self, compound_node_id: NodeId, lang_id: u16, text: &str) {
        self.surface.entry((compound_node_id, lang_id)).or_insert_with(|| Box::from(text));
    }

    // dans impl Memory
    /// surface — À quoi ça sert : relire le texte d'origine.
    /// Exemple : `surface(e, 1)` rend « Rust is fast » ; `surface(e, 2)` rend rien.
    /// Ce qu'elle fait : rend le texte de la clé (composé, langue), en `&str` (`map(|text| &**text)`), ou rien.
    pub fn surface(&self, compound_node_id: NodeId, lang_id: u16) -> Option<&str> {
        self.surface.get(&(compound_node_id, lang_id)).map(|text| &**text)
    }

    // dans impl Memory
    /// set_motif — À quoi ça sert : poser la confiance d'un motif, pour une tête ou pour toutes.
    /// Exemple : `set_motif(vec![8, 58], None, 0.8)` ; `set_motif(vec![8, 58], None, 1.0)` retire l'entrée.
    /// Ce qu'elle fait : si la confiance vaut 1,0 à 1e-9 près, retire la clé ; sinon l'insère ou la remplace.
    pub fn set_motif(&mut self, role_node_ids: Vec<NodeId>, head_node_id: Option<NodeId>, confidence: f32) {
        if (confidence - 1.0).abs() < 1e-9 {
            self.motifs.remove(&(role_node_ids, head_node_id));
        } else {
            self.motifs.insert((role_node_ids, head_node_id), confidence);
        }
    }

    // dans impl Memory
    /// motif_confidence — À quoi ça sert : la confiance à appliquer à un pas.
    /// Exemple : après `set_motif(vec![8, 58], None, 0.8)`, `motif_confidence(&[8, 58], Some(tête))` vaut 0,8 ;
    /// un motif inconnu vaut 1,0.
    /// Ce qu'elle fait : 1. cherche la clé (rôles, tête) ; 2. si elle manque et qu'une tête était donnée, cherche (rôles,
    /// aucune tête) ; 3. si rien, rend 1,0.
    pub fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        self.motifs
            .get(&(role_node_ids.to_vec(), head_node_id))
            .or_else(|| head_node_id.and_then(|_| self.motifs.get(&(role_node_ids.to_vec(), None))))
            .copied()
            .unwrap_or(1.0)
    }

    // dans impl Memory
    /// motifs — À quoi ça sert : relire la table des motifs.
    /// Exemple : après l'exemple, `[(vec![8, 58], None, 0.8)]` (ordre du hachage non garanti).
    /// Ce qu'elle fait : rend chaque entrée en (rôles, tête, confiance).
    pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
        self.motifs.iter().map(|((role_node_ids, head_node_id), confidence)| (role_node_ids.clone(), *head_node_id, *confidence)).collect()
    }

    // dans impl Memory
    /// set_confidence — À quoi ça sert : poser la confiance d'un nœud dérivé (schéma, étape 8).
    /// Exemple : `set_confidence(schéma, 0.92)` ; puis `confidence(schéma)` rend `Some(0.92)`.
    /// Ce qu'elle fait : `self.confidence.insert(node_id, confidence);`.
    pub fn set_confidence(&mut self, node_id: NodeId, confidence: f32) {
        self.confidence.insert(node_id, confidence);
    }

    // dans impl Memory
    /// confidence — À quoi ça sert : relire la confiance d'un nœud dérivé.
    /// Exemple : `confidence(schéma)` rend `Some(0.92)` ; sur une notion lue, rien.
    /// Ce qu'elle fait : rend `self.confidence.get(&node_id).copied()`.
    pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
        self.confidence.get(&node_id).copied()
    }
}