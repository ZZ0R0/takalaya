//! Le rendu par les règles (D87 à D90) : un nœud écrit à partir de son type, de ses parties, et du **gabarit** que le schéma range
//! dans le calque de ce type (la règle `rendu`, D87). takalaya ne connaît aucun langage : les mots-clés, les séparateurs, les
//! priorités des opérateurs et l'indentation sont dans le texte des gabarits, écrits par le schéma (pour Python :
//! `Cortex/poc/code_python/schema.py`).
//!
//! Trois cas (D89) :
//! - un nœud **existant** (une étendue dans le texte de la base) garde son texte source, chaque descendant modifié réécrit à sa place ;
//! - un nœud **neuf** s'écrit par son gabarit, ses parties existantes gardant leur texte ;
//! - un nœud existant **dont les parties ont changé** dans la version est réécrit au plus près : son gabarit, lu sur la base et sur la
//!   version, donne deux suites (texte, partie, texte…) ; les parties communes servent d'ancres ; entre deux ancres, le texte source
//!   est recopié si rien n'a changé, ou si l'ajout (le retrait) est au bord d'une ancre ; sinon le morceau est écrit par le gabarit.
//!
//! Exemple : `est_date` reçoit le paramètre#2 `strict` dans une version ; `def est_date(base: str) -> bool:` devient `def
//! est_date(base: str, strict: bool=False) -> bool:`, le reste du fichier inchangé octet pour octet.
use crate::calque::{general_role, is_schema_type, path, type_of};
use crate::layer::{Fold, Read};
use crate::memory::Memory;
use crate::reserved::{ROLE, TYPE};
use crate::schema::{is_a_type, resolve, SchemaError};
use crate::archive::ArchivedView;
use crate::version::VersionId;
use crate::{Count, NodeId, Takalaya, TakalayaError};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::rc::Rc;

/// La garde des chaînes de remplacements et de la récursion (une base abîmée ne fait pas tourner en rond).
const GUARD: usize = 4_096;

// ═══════════════════════════════ le gabarit lu (D88) ═══════════════════════════════

/// Un rôle nommé dans un gabarit, résolu en id à la lecture du gabarit : un rôle du schéma, l'élément courant (`{.}`), ou la partie
/// de même rang que l'élément courant (`{clé#.}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoleRef {
    Role(NodeId),
    Current,
    SameRank(NodeId),
}

/// La priorité de contexte qu'une partie donne à son enfant (`@N`, `@N+`, `@#`, `@#+K`, `@#+`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrecSpec {
    Default,
    Absolute(u32),
    AbsolutePlusIndex(u32),
    Own(u32),
    OwnPlusIndex,
}

/// La priorité d'un nœud (`{#13}`, ou `{#attribut:opérateur +=13 -=13 …}` : selon le nom de la cible d'un rôle).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PrecDecl {
    Fixed(u32),
    ByRole(RoleRef, Vec<(String, u32)>),
}

/// La forme d'une partie : seule, en liste séparée, en bloc indenté, chaque élément par un sous-gabarit, ou un texte répété.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    Single,
    List(Vec<Piece>),
    Block(String),
    Each(Vec<Piece>, Vec<Piece>),
    Repeat(String),
    /// D131 : `{R¶PAS¶SÉP}` — un élément par ligne, indenté d'un pas de plus que le nœud, séparés par SÉP (écrit après chaque élément
    /// sauf le dernier).
    Lines(String, Vec<Piece>),
    /// D131 : `{R⇥SÉP}` — les éléments à la suite, séparés par SÉP ; un élément qui ne tient plus dans la largeur en vigueur passe à la
    /// ligne suivante, à la colonne notée par `{⇤}` (le séparateur perd ses blancs de fin).
    Fill(Vec<Piece>),
}

/// Une partie d'un gabarit : `{R1|R2»mode@N*, }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    alternatives: Vec<RoleRef>,
    mode: Option<String>,
    prec: PrecSpec,
    form: Form,
}

/// Le sujet d'un terme de condition : le nœud, ou son voisin dans la liste où il est écrit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sibling {
    Own,
    Previous,
    Next,
}

/// Un terme de condition (D88) : présence, absence, égalité ou différence du nom de la cible, type de la seule cible, nombre de
/// cibles, mode reçu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TermKind {
    Present(Vec<RoleRef>),
    Absent(Vec<RoleRef>),
    Equals(Vec<RoleRef>, String),
    Differs(Vec<RoleRef>, String),
    TypeIs(Vec<RoleRef>, NodeId),
    Count(Vec<RoleRef>, usize),
    Mode(String),
    /// D131 : `≤N` — la branche « alors » tient-elle dans N colonnes ? `≤` : dans la largeur de la plus longue ligne du fichier source ;
    /// `≤N+` : dans la plus grande des deux. N'a de sens que seul dans sa condition ; évalué en écrivant (`run`), vrai partout ailleurs.
    Fits(Option<u32>, bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Term {
    sibling: Sibling,
    kind: TermKind,
}

/// Un morceau de gabarit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(String),
    /// `\n` : un saut de ligne suivi de l'indentation courante.
    Fill,
    /// `\N` : un saut de ligne seul.
    Newline,
    /// `{$}` : le nom du nœud.
    OwnName,
    /// `{@N}` : la priorité de contexte par défaut des parties de ce gabarit.
    DefaultContext(u32),
    /// `{#…}` : la priorité du nœud.
    Prec(PrecDecl),
    /// `[ … ]` : écrit si chaque partie qu'il nomme directement est présente.
    Group(Vec<Piece>),
    /// D131 : `{⇤}` : la colonne courante notée, où une liste remplie (`{R⇥SÉP}`) continue ses lignes.
    Align,
    /// `{?COND}…{:}…{;}` : une disjonction de conjonctions, puis les deux branches.
    Cond(Vec<Vec<Term>>, Vec<Piece>, Vec<Piece>),
    Slot(Slot),
}

/// Un gabarit lu : ses morceaux, noms résolus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Template {
    pieces: Vec<Piece>,
    /// D126 : le gabarit lit le contexte du nœud (un mode reçu `{?»elif}`, un voisin `{?←…}`) : son texte peut changer quand le nœud
    /// est recopié ailleurs ; sinon il ne dépend que de ses parties.
    reads_context: bool,
}

/// reads_context — Ce qu'elle fait (D126) : vrai si un terme de condition des morceaux (sous-gabarits compris) lit un mode ou un voisin.
fn reads_context(pieces: &[Piece]) -> bool {
    pieces.iter().any(|piece| match piece {
        Piece::Group(inner) => reads_context(inner),
        Piece::Cond(condition, then_pieces, else_pieces) => {
            condition.iter().flatten().any(|term| term.sibling != Sibling::Own || matches!(term.kind, TermKind::Mode(_)))
                || reads_context(then_pieces)
                || reads_context(else_pieces)
        }
        Piece::Slot(slot) => match &slot.form {
            Form::List(separator) => reads_context(separator),
            Form::Each(template, separator) => reads_context(template) || reads_context(separator),
            _ => false,
        },
        _ => false,
    })
}

/// Où s'arrête une suite de morceaux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    End,
    Bracket,
    Else,
    EndCond,
    Percent,
    Brace,
}

/// Le lecteur de gabarits : le texte en caractères, la position, et les deux recherches de noms (rôle, type) du schéma du type.
struct Parser<'p> {
    chars: Vec<char>,
    at: usize,
    role_of: &'p dyn Fn(&str) -> Option<NodeId>,
    type_of: &'p dyn Fn(&str) -> Option<NodeId>,
}

/// Les caractères qui terminent un nom de rôle dans une partie.
const ROLE_END: [char; 10] = ['|', '»', '@', '*', '%', '/', '×', '¶', '⇥', '}'];

impl<'p> Parser<'p> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn starts_with(&self, text: &str) -> bool {
        let wanted: Vec<char> = text.chars().collect();
        self.chars.len() >= self.at + wanted.len() && self.chars[self.at..self.at + wanted.len()] == wanted[..]
    }

    fn error(&self, message: &str) -> String {
        format!("{message} (caractère {})", self.at)
    }

    /// sequence — Ce qu'elle fait : les morceaux jusqu'à l'une des fins permises ; rend les morceaux et la fin trouvée.
    fn sequence(&mut self, stops: &[Stop]) -> Result<(Vec<Piece>, Stop), String> {
        let mut pieces: Vec<Piece> = Vec::new();
        let mut text = String::new();
        let flush = |text: &mut String, pieces: &mut Vec<Piece>| {
            if !text.is_empty() {
                pieces.push(Piece::Text(std::mem::take(text)));
            }
        };
        loop {
            let Some(character) = self.peek() else {
                if stops.contains(&Stop::End) {
                    flush(&mut text, &mut pieces);
                    return Ok((pieces, Stop::End));
                }
                return Err(self.error("fin du gabarit inattendue"));
            };
            match character {
                '\\' => {
                    self.at += 1;
                    match self.peek() {
                        Some('n') => {
                            flush(&mut text, &mut pieces);
                            pieces.push(Piece::Fill);
                        }
                        Some('N') => {
                            flush(&mut text, &mut pieces);
                            pieces.push(Piece::Newline);
                        }
                        Some(escaped) => text.push(escaped),
                        None => return Err(self.error("échappement en fin de gabarit")),
                    }
                    self.at += 1;
                }
                '[' => {
                    self.at += 1;
                    flush(&mut text, &mut pieces);
                    let (inner, _) = self.sequence(&[Stop::Bracket])?;
                    pieces.push(Piece::Group(inner));
                }
                ']' if stops.contains(&Stop::Bracket) => {
                    self.at += 1;
                    flush(&mut text, &mut pieces);
                    return Ok((pieces, Stop::Bracket));
                }
                ']' => return Err(self.error("crochet fermant sans ouvrant")),
                '%' if stops.contains(&Stop::Percent) => {
                    self.at += 1;
                    flush(&mut text, &mut pieces);
                    return Ok((pieces, Stop::Percent));
                }
                '}' if stops.contains(&Stop::Brace) => {
                    self.at += 1;
                    flush(&mut text, &mut pieces);
                    return Ok((pieces, Stop::Brace));
                }
                '}' => return Err(self.error("accolade fermante sans ouvrante")),
                '{' => {
                    flush(&mut text, &mut pieces);
                    if self.starts_with("{:}") {
                        if !stops.contains(&Stop::Else) {
                            return Err(self.error("{:} hors d'une condition"));
                        }
                        self.at += 3;
                        return Ok((pieces, Stop::Else));
                    }
                    if self.starts_with("{;}") {
                        if !stops.contains(&Stop::EndCond) {
                            return Err(self.error("{;} hors d'une condition"));
                        }
                        self.at += 3;
                        return Ok((pieces, Stop::EndCond));
                    }
                    if self.starts_with("{$}") {
                        self.at += 3;
                        pieces.push(Piece::OwnName);
                        continue;
                    }
                    if self.starts_with("{⇤}") {
                        self.at += 3;
                        pieces.push(Piece::Align);
                        continue;
                    }
                    self.at += 1;
                    match self.peek() {
                        Some('?') => {
                            self.at += 1;
                            let condition_text = self.raw_until_brace()?;
                            let condition = self.condition(&condition_text)?;
                            let (then_pieces, stop) = self.sequence(&[Stop::Else, Stop::EndCond])?;
                            let else_pieces = if stop == Stop::Else { self.sequence(&[Stop::EndCond])?.0 } else { Vec::new() };
                            pieces.push(Piece::Cond(condition, then_pieces, else_pieces));
                        }
                        Some('#') => {
                            self.at += 1;
                            let declaration = self.raw_until_brace()?;
                            pieces.push(Piece::Prec(self.precedence(&declaration)?));
                        }
                        Some('@') => {
                            self.at += 1;
                            let number = self.raw_until_brace()?;
                            pieces.push(Piece::DefaultContext(number.trim().parse().map_err(|_| self.error("{@N} : N n'est pas un nombre"))?));
                        }
                        _ => pieces.push(Piece::Slot(self.slot()?)),
                    }
                }
                other => {
                    text.push(other);
                    self.at += 1;
                }
            }
        }
    }

    /// raw_until_brace — Ce qu'elle fait : le texte jusqu'à l'accolade fermante (consommée), les échappements gardés tels quels.
    fn raw_until_brace(&mut self) -> Result<String, String> {
        let mut text = String::new();
        loop {
            match self.peek() {
                None => return Err(self.error("accolade fermante manquante")),
                Some('}') => {
                    self.at += 1;
                    return Ok(text);
                }
                Some('\\') => {
                    text.push('\\');
                    self.at += 1;
                    if let Some(escaped) = self.peek() {
                        text.push(escaped);
                        self.at += 1;
                    }
                }
                Some(character) => {
                    text.push(character);
                    self.at += 1;
                }
            }
        }
    }

    /// text_pieces_until_brace — Ce qu'elle fait : un séparateur : du texte, `\n` et `\N`, jusqu'à l'accolade fermante (consommée).
    fn text_pieces_until_brace(&mut self) -> Result<Vec<Piece>, String> {
        let raw = self.raw_until_brace()?;
        Ok(text_pieces(&raw))
    }

    /// plain_until_brace — Ce qu'elle fait : un texte simple (l'indentation d'un bloc, le texte répété), échappements résolus.
    fn plain_until_brace(&mut self) -> Result<String, String> {
        let raw = self.raw_until_brace()?;
        Ok(unescape(&raw))
    }

    fn role_ref(&self, name: &str) -> Result<RoleRef, String> {
        if name == "." {
            return Ok(RoleRef::Current);
        }
        if let Some(general) = name.strip_suffix("#.") {
            return (self.role_of)(general).map(RoleRef::SameRank).ok_or_else(|| format!("rôle inconnu « {general} »"));
        }
        (self.role_of)(name).map(RoleRef::Role).ok_or_else(|| format!("rôle inconnu « {name} »"))
    }

    /// slot — Ce qu'elle fait : une partie, après son accolade ouvrante : les rôles (`|`), le mode, la priorité, la forme.
    fn slot(&mut self) -> Result<Slot, String> {
        let mut alternatives = Vec::new();
        let mut name = String::new();
        loop {
            match self.peek() {
                None => return Err(self.error("partie non fermée")),
                Some(character) if ROLE_END.contains(&character) => {
                    if name.is_empty() {
                        return Err(self.error("partie sans rôle"));
                    }
                    alternatives.push(self.role_ref(&name)?);
                    name.clear();
                    if character == '|' {
                        self.at += 1;
                        continue;
                    }
                    break;
                }
                Some(character) => {
                    name.push(character);
                    self.at += 1;
                }
            }
        }
        let mut mode = None;
        if self.peek() == Some('»') {
            self.at += 1;
            let mut mode_name = String::new();
            while let Some(character) = self.peek() {
                if ['@', '*', '%', '/', '×', '¶', '⇥', '}'].contains(&character) {
                    break;
                }
                mode_name.push(character);
                self.at += 1;
            }
            mode = Some(mode_name);
        }
        let mut prec = PrecSpec::Default;
        if self.peek() == Some('@') {
            self.at += 1;
            if self.peek() == Some('#') {
                self.at += 1;
                if self.peek() == Some('+') {
                    self.at += 1;
                    let digits = self.digits();
                    prec = if digits.is_empty() { PrecSpec::OwnPlusIndex } else { PrecSpec::Own(digits.parse().unwrap_or(0)) };
                } else {
                    prec = PrecSpec::Own(0);
                }
            } else {
                let digits = self.digits();
                let number: u32 = digits.parse().map_err(|_| self.error("@ sans nombre"))?;
                if self.peek() == Some('+') {
                    self.at += 1;
                    prec = PrecSpec::AbsolutePlusIndex(number);
                } else {
                    prec = PrecSpec::Absolute(number);
                }
            }
        }
        let form = match self.peek() {
            Some('}') => {
                self.at += 1;
                Form::Single
            }
            Some('*') => {
                self.at += 1;
                Form::List(self.text_pieces_until_brace()?)
            }
            Some('/') => {
                self.at += 1;
                Form::Block(self.plain_until_brace()?)
            }
            Some('×') => {
                self.at += 1;
                Form::Repeat(self.plain_until_brace()?)
            }
            Some('⇥') => {
                self.at += 1;
                Form::Fill(self.text_pieces_until_brace()?)
            }
            Some('¶') => {
                self.at += 1;
                let raw = self.raw_until_brace()?;
                let (step, separator) = raw.split_once('¶').ok_or_else(|| self.error("{R¶PAS¶SÉP} attendu"))?;
                Form::Lines(unescape(step), text_pieces(separator))
            }
            Some('%') => {
                self.at += 1;
                let (template, stop) = self.sequence(&[Stop::Percent, Stop::Brace])?;
                let separator = if stop == Stop::Percent { self.text_pieces_until_brace()? } else { Vec::new() };
                Form::Each(template, separator)
            }
            _ => return Err(self.error("forme de partie inconnue")),
        };
        Ok(Slot { alternatives, mode, prec, form })
    }

    fn digits(&mut self) -> String {
        let mut digits = String::new();
        while let Some(character) = self.peek() {
            if !character.is_ascii_digit() {
                break;
            }
            digits.push(character);
            self.at += 1;
        }
        digits
    }

    /// path — Ce qu'elle fait : un chemin de rôles d'une condition : `R`, `R.S`, `.` (l'élément), `R#.` (le même rang) ; vide (`←`,
    /// `←~T`, `←!`) : le sujet lui-même — le nœud, ou son voisin dans la liste (D106).
    fn path(&self, text: &str) -> Result<Vec<RoleRef>, String> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        if text == "." {
            return Ok(vec![RoleRef::Current]);
        }
        let segments: Vec<&str> = text.split('.').collect();
        let mut path = Vec::new();
        let mut index = 0;
        while index < segments.len() {
            let segment = segments[index];
            if let Some(general) = segment.strip_suffix('#')
                && index + 1 < segments.len()
                && segments[index + 1].is_empty()
            {
                path.push((self.role_of)(general).map(RoleRef::SameRank).ok_or_else(|| format!("rôle inconnu « {general} »"))?);
                index += 2;
                continue;
            }
            if segment.is_empty() {
                path.push(RoleRef::Current);
            } else {
                path.push(self.role_ref(segment)?);
            }
            index += 1;
        }
        Ok(path)
    }

    /// condition — Ce qu'elle fait : `A&B|C` en disjonction de conjonctions de termes (échappements respectés).
    fn condition(&self, text: &str) -> Result<Vec<Vec<Term>>, String> {
        let mut disjunction = Vec::new();
        for alternative in split_escaped(text, '|') {
            let mut conjunction = Vec::new();
            for term_text in split_escaped(&alternative, '&') {
                conjunction.push(self.term(&term_text)?);
            }
            disjunction.push(conjunction);
        }
        Ok(disjunction)
    }

    fn term(&self, text: &str) -> Result<Term, String> {
        let (sibling, rest) = if let Some(rest) = text.strip_prefix('←') {
            (Sibling::Previous, rest)
        } else if let Some(rest) = text.strip_prefix('→') {
            (Sibling::Next, rest)
        } else {
            (Sibling::Own, text)
        };
        if let Some(mode) = rest.strip_prefix('»') {
            return Ok(Term { sibling, kind: TermKind::Mode(unescape(mode)) });
        }
        if let Some(width) = rest.strip_prefix('≤') {
            let width = width.trim();
            let (width, at_least) = match width.strip_suffix('+') {
                Some(number) => (number, true),
                None => (width, false),
            };
            let width = if width.is_empty() { None } else { Some(width.parse::<u32>().map_err(|_| format!("≤N : « {width} » n'est pas un nombre"))?) };
            return Ok(Term { sibling, kind: TermKind::Fits(width, at_least) });
        }
        if let Some(path_text) = rest.strip_prefix('!') {
            return Ok(Term { sibling, kind: TermKind::Absent(self.path(path_text)?) });
        }
        if let Some(count_text) = rest.strip_prefix('#') {
            let (path_text, count) = count_text.split_once('=').ok_or("#R=K attendu")?;
            let count: usize = count.trim().parse().map_err(|_| "#R=K : K n'est pas un nombre".to_string())?;
            return Ok(Term { sibling, kind: TermKind::Count(self.path(path_text)?, count) });
        }
        let operator_at = rest.char_indices().find(|&(_, character)| ['≠', '~', '='].contains(&character));
        let kind = match operator_at {
            None => TermKind::Present(self.path(rest)?),
            Some((at, operator)) => {
                let path = self.path(&rest[..at])?;
                let value = unescape(&rest[at + operator.len_utf8()..]);
                match operator {
                    '≠' => TermKind::Differs(path, value),
                    '=' => TermKind::Equals(path, value),
                    _ => TermKind::TypeIs(path, (self.type_of)(&value).ok_or_else(|| format!("type inconnu « {value} »"))?),
                }
            }
        };
        Ok(Term { sibling, kind })
    }

    /// precedence — Ce qu'elle fait : `13` ou `attribut:opérateur +=13 -=13 **=16` (la valeur coupée au dernier `=`).
    fn precedence(&self, text: &str) -> Result<PrecDecl, String> {
        let mut tokens = text.split_whitespace();
        let first = tokens.next().ok_or("{#} vide")?;
        if let Ok(number) = first.parse::<u32>() {
            return Ok(PrecDecl::Fixed(number));
        }
        let role = self.role_ref(first)?;
        let mut table = Vec::new();
        for token in tokens {
            let (value, number) = token.rsplit_once('=').ok_or_else(|| format!("priorité « {token} » sans =N"))?;
            table.push((unescape(value), number.parse::<u32>().map_err(|_| format!("priorité « {token} » : N n'est pas un nombre"))?));
        }
        Ok(PrecDecl::ByRole(role, table))
    }
}

/// unescape — Ce qu'elle fait : `\x` → `x` (le texte d'une valeur, d'une indentation).
fn unescape(text: &str) -> String {
    let mut result = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            if let Some(escaped) = characters.next() {
                result.push(escaped);
            }
        } else {
            result.push(character);
        }
    }
    result
}

/// text_pieces — Ce qu'elle fait : un séparateur en morceaux : texte, `\n` (saut et indentation), `\N` (saut seul).
fn text_pieces(raw: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut characters = raw.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some(marker @ ('n' | 'N')) => {
                if !text.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut text)));
                }
                pieces.push(if marker == 'n' { Piece::Fill } else { Piece::Newline });
            }
            Some(escaped) => text.push(escaped),
            None => {}
        }
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    pieces
}

/// split_escaped — Ce qu'elle fait : coupe au séparateur non échappé ; les échappements restent dans les morceaux.
fn split_escaped(text: &str, separator: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            parts.last_mut().unwrap().push('\\');
            if let Some(escaped) = characters.next() {
                parts.last_mut().unwrap().push(escaped);
            }
        } else if character == separator {
            parts.push(String::new());
        } else {
            parts.last_mut().unwrap().push(character);
        }
    }
    parts
}

/// parse_template — À quoi ça sert (D88) : lire un gabarit, ses noms résolus par les deux recherches données (celles du schéma du
/// type). Exemple : `parse_template("\\nreturn[ {valeur}]", …)` rend `[Fill, Text("return"), Group([Text(" "), Slot(valeur)])]`.
/// Ce qu'elle fait : la suite de morceaux jusqu'à la fin ; une erreur dit quoi et où.
pub(crate) fn parse_template(text: &str, role_of: &dyn Fn(&str) -> Option<NodeId>, type_of: &dyn Fn(&str) -> Option<NodeId>) -> Result<Template, String> {
    let mut parser = Parser { chars: text.chars().collect(), at: 0, role_of, type_of };
    let (pieces, _) = parser.sequence(&[Stop::End])?;
    let reads_context = reads_context(&pieces);
    Ok(Template { pieces, reads_context })
}

// ═══════════════════════════════ ce qu'on écrit : le texte, les endroits, les morceaux recopiés ═══════════════════════════════

/// Le texte rendu, avec (si on le demande) l'endroit où chaque nœud a été écrit et chaque morceau de texte source recopié tel quel
/// (D90 : ce que `fold_into` lit pour donner leurs étendues aux nœuds).
#[derive(Default)]
pub(crate) struct Out {
    pub(crate) text: String,
    /// (nœud, début, fin) dans `text`.
    pub(crate) records: Vec<(NodeId, u32, u32)>,
    /// (début dans `text`, début dans le texte source, longueur).
    pub(crate) segments: Vec<(u32, u32, u32)>,
    recording: bool,
    /// Le mode « préfixe » : on n'écrit que les blancs du début, et on s'arrête au premier caractère qui n'en est pas un.
    prefix_only: bool,
    stopped: bool,
    /// D122 : un nœud existant recopié à une autre indentation que la sienne (un bloc rangé sous un `si` neuf) : chaque ligne recopiée qui
    /// commence par l'ancienne indentation reçoit la nouvelle, sauf dans les étendues protégées (un texte sur plusieurs lignes d'une feuille :
    /// une chaîne entre triples guillemets garde sa valeur).
    reindent: Option<Reindent>,
    /// D131 : la colonne où ce rendu commence (un rendu écrit à part puis ajouté à son parent) : de quoi savoir où tombe sa première ligne.
    column_base: usize,
}

/// D122 : (ancienne indentation, nouvelle, étendues protégées dans le texte source).
#[derive(Clone)]
struct Reindent {
    old: String,
    new: String,
    protected: Vec<(u32, u32)>,
}

impl Out {
    fn new(recording: bool) -> Out {
        Out { recording, ..Out::default() }
    }

    /// at_column — Ce qu'elle fait (D131) : un rendu à part qui commence à la colonne `column` de son parent.
    fn at_column(recording: bool, column: usize) -> Out {
        Out { recording, column_base: column, ..Out::default() }
    }

    /// column — Ce qu'elle fait (D131) : la colonne (en caractères) où le prochain texte sera écrit.
    fn column(&self) -> usize {
        match self.text.rfind('\n') {
            Some(at) => self.text[at + 1..].chars().count(),
            None => self.column_base + self.text.chars().count(),
        }
    }

    /// append — Ce qu'elle fait (D131) : ajoute un autre rendu tel quel, ses endroits et morceaux décalés.
    fn append(&mut self, other: Out) {
        if self.stopped {
            return;
        }
        let base = self.text.len() as u32;
        self.text.push_str(&other.text);
        if self.recording {
            self.records.extend(other.records.into_iter().map(|(node_id, start, end)| (node_id, base + start, base + end)));
            self.segments.extend(other.segments.into_iter().map(|(out_start, source_start, length)| (base + out_start, source_start, length)));
        }
    }

    fn prefix_mode() -> Out {
        Out { prefix_only: true, ..Out::default() }
    }

    fn len(&self) -> usize {
        self.text.len()
    }

    /// push — Ce qu'elle fait : ajoute un texte ; en mode préfixe, ses blancs de tête seulement, puis s'arrête.
    fn push(&mut self, text: &str) {
        if self.stopped {
            return;
        }
        if self.prefix_only {
            for character in text.chars() {
                if character.is_whitespace() {
                    self.text.push(character);
                } else {
                    self.stopped = true;
                    return;
                }
            }
        } else {
            self.text.push_str(text);
        }
    }

    /// push_template — Ce qu'elle fait (D126) : un texte du gabarit écrit dans une réécriture au plus près, lu à l'indentation de la
    /// source ; quand le nœud est réécrit à une autre indentation (`reindent`), chaque saut de ligne suivi de l'ancienne indentation
    /// reçoit la nouvelle, comme un morceau recopié.
    fn push_template(&mut self, text: &str) {
        let Some(reindent) = self.reindent.clone().filter(|_| !self.prefix_only && text.contains('\n')) else {
            self.push(text);
            return;
        };
        let mut lines = text.split('\n');
        if let Some(first) = lines.next() {
            self.push(first);
        }
        for line in lines {
            self.push("\n");
            match line.strip_prefix(reindent.old.as_str()) {
                Some(rest) if !line.is_empty() => {
                    self.push(&reindent.new);
                    self.push(rest);
                }
                _ => self.push(line),
            }
        }
    }

    /// copy — Ce qu'elle fait : recopie `source[start..end]`, et note le morceau.
    fn copy(&mut self, source: &str, start: u32, end: u32) {
        if end <= start || self.stopped {
            return;
        }
        if !self.prefix_only
            && let Some(reindent) = self.reindent.clone()
            && source[start as usize..end as usize].contains('\n')
        {
            // D122 : ligne par ligne ; après un saut de ligne hors des étendues protégées, l'ancienne indentation devient la nouvelle
            let mut cursor = start;
            while cursor < end {
                let line_end = source[cursor as usize..end as usize].find('\n').map(|at| cursor + at as u32 + 1).unwrap_or(end);
                self.copy_plain(source, cursor, line_end);
                cursor = line_end;
                let protected = reindent.protected.iter().any(|&(from, to)| from < cursor && cursor < to);
                if cursor < end && !protected && source[cursor as usize..end as usize].starts_with(&reindent.old) {
                    self.push(&reindent.new);
                    cursor += reindent.old.len() as u32;
                }
            }
            return;
        }
        self.copy_plain(source, start, end);
    }

    /// copy_plain — Ce qu'elle fait : recopie `source[start..end]` tel quel, et note le morceau.
    fn copy_plain(&mut self, source: &str, start: u32, end: u32) {
        if end <= start || self.stopped {
            return;
        }
        if self.recording && !self.prefix_only {
            self.segments.push((self.text.len() as u32, start, end - start));
        }
        self.push(&source[start as usize..end as usize]);
    }

    /// record — Ce qu'elle fait : note l'endroit d'un nœud écrit depuis `start`, ses blancs de tête exclus (une étendue commence au
    /// premier caractère du nœud) — sauf pour un nœud fait de blancs (des lignes vides, D107) : son étendue est ce texte.
    fn record(&mut self, node_id: NodeId, start: usize) {
        if !self.recording || self.prefix_only {
            return;
        }
        let end = self.text.len();
        let written = &self.text[start..end];
        let leading = if written.trim_start().is_empty() { 0 } else { written.len() - written.trim_start().len() };
        self.records.push((node_id, (start + leading) as u32, end as u32));
    }

    /// append_trimmed — Ce qu'elle fait : ajoute un autre rendu sans ses blancs de tête, ses endroits et morceaux décalés (ceux qui
    /// tombent dans les blancs coupés sont rognés).
    fn append_trimmed(&mut self, other: Out) {
        if self.stopped {
            return;
        }
        let cut = (other.text.len() - other.text.trim_start().len()) as u32;
        let base = self.text.len() as u32;
        if self.prefix_only {
            self.push(&other.text[cut as usize..]);
            return;
        }
        self.text.push_str(&other.text[cut as usize..]);
        if !self.recording {
            return;
        }
        // un rendu fait de blancs (des lignes vides, D107) : le texte qui le précède les porte déjà (la suite du gabarit du parent) ;
        // ses nœuds y prennent leur endroit
        let blank_tail = cut as usize == other.text.len() && !other.text.is_empty() && self.text.ends_with(&other.text);
        for (node_id, start, end) in other.records {
            if blank_tail {
                let tail = base - cut;
                self.records.push((node_id, tail + start, tail + end));
                continue;
            }
            if end <= cut && end > start {
                continue;
            }
            self.records.push((node_id, base + start.max(cut) - cut, base + end.max(cut) - cut));
        }
        for (out_start, source_start, length) in other.segments {
            if out_start + length <= cut {
                continue;
            }
            let skip = cut.saturating_sub(out_start);
            self.segments.push((base + out_start + skip - cut, source_start + skip, length - skip));
        }
    }
}

// ═══════════════════════════════ le moteur ═══════════════════════════════

/// Ce qu'on lit : la base, ou la version (le pli de sa pile).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
    Base,
    Version,
}

/// Le contexte d'un nœud écrit : l'indentation de sa ligne, le mode reçu, la priorité de contexte, ses voisins dans la liste.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Ctx {
    indent: String,
    mode: Option<String>,
    prec: u32,
    previous: Option<NodeId>,
    next: Option<NodeId>,
}

/// Ce qu'on écrit entre deux parties neuves d'une réécriture au plus près (D121) : un texte du gabarit, ou un morceau du texte source.
enum Written {
    Text(String),
    Source(u32, u32),
}

/// Un morceau de la suite qu'un gabarit donne d'un nœud (D89) : du texte, ou une partie (avec son contexte).
#[derive(Clone, Debug)]
enum Token {
    Text(String),
    Child(NodeId, Ctx),
}

/// L'état d'un gabarit en cours d'écriture : le nœud, le côté lu, le contexte reçu, la priorité par défaut des parties, la priorité
/// du nœud, l'élément courant d'un sous-gabarit (nœud, rang, position).
#[derive(Clone)]
struct Frame<'f> {
    node: NodeId,
    side: Side,
    ctx: &'f Ctx,
    default_prec: u32,
    own_prec: Option<u32>,
    element: Option<(NodeId, f64)>,
    /// D131 : la colonne notée par `{⇤}`, où une liste remplie (`{R⇥SÉP}`) continue ses lignes.
    align: Option<usize>,
}

/// Où va ce qu'un gabarit écrit : le texte, ou la suite de morceaux.
enum Sink<'s> {
    Render(&'s mut Out),
    Trace(&'s mut Vec<Token>),
}

/// push_text — Ce qu'elle fait : ajoute du texte à une suite de morceaux (collé au texte précédent).
fn push_text(tokens: &mut Vec<Token>, text: &str) {
    if let Some(Token::Text(last)) = tokens.last_mut() {
        last.push_str(text);
    } else if !text.is_empty() {
        tokens.push(Token::Text(text.to_string()));
    }
}

impl Sink<'_> {
    fn text(&mut self, text: &str) {
        match self {
            Sink::Render(out) => out.push(text),
            Sink::Trace(tokens) => push_text(tokens, text),
        }
    }

    fn stopped(&self) -> bool {
        matches!(self, Sink::Render(out) if out.stopped)
    }
}

/// Les cibles d'un nœud, par rôle général : (rang, cible), triées (la partie sans rang en premier, rang 0).
type Targets = FxHashMap<NodeId, Vec<(f64, NodeId)>>;

/// Le cache des gabarits lus : (type, côté) → le gabarit, ou rien (un type sans règle `rendu`).
type TemplateCache = FxHashMap<(NodeId, Side), Option<Rc<Template>>>;

/// Le moteur de rendu d'un fichier (ou d'un nœud) : la base, la version et ce qu'elle a changé, les caches d'une écriture.
pub(crate) struct Renderer<'t, B: RenderBase> {
    /// La base lue (D133) : la base chargée (`Takalaya`) ou l'archive mappée (`ArchivedView`) ; ses noms, ses étendues, ses gabarits.
    base: &'t B,
    /// Ses lectures du trait `Read` (`Memory`, ou l'archive elle-même).
    memory: &'t B::Reader,
    fold: Option<Fold<'t, B::Reader>>,
    /// Les seules règles : aucun texte source (`render_rules`).
    rules_only: bool,
    file: Option<NodeId>,
    source: &'t str,
    replacements: FxHashMap<NodeId, NodeId>,
    origins: FxHashMap<NodeId, NodeId>,
    /// Les parents reconstruits par D78 : nœud neuf → l'ancien, dont il a le texte.
    rebuilt_origins: FxHashMap<NodeId, NodeId>,
    texts: FxHashMap<NodeId, Box<str>>,
    /// Les nœuds réécrits au plus près (D89 point 4), et les éditions du fichier triées : (début, fin, nœud).
    dirty: FxHashSet<NodeId>,
    edits: Vec<(u32, u32, NodeId)>,
    /// Les nœuds en cours d'écriture (un remplaçant qui contient l'ancien, une partie qui contient son parent de même étendue).
    active: RefCell<Vec<NodeId>>,
    templates: RefCell<TemplateCache>,
    targets: RefCell<FxHashMap<(NodeId, Side), Rc<Targets>>>,
    generals: RefCell<FxHashMap<NodeId, (NodeId, f64)>>,
    contexts: RefCell<FxHashMap<NodeId, Ctx>>,
    /// D126 : la suite de la base de chaque parent lu par `context_of` (sans elle, chaque enfant d'un fichier retraçait le fichier).
    parent_traces: RefCell<FxHashMap<NodeId, Option<Rc<Vec<Token>>>>>,
    /// D131 : la largeur (en caractères) de la plus longue ligne du texte source du fichier — ce que `{?≤}` lit.
    width: Option<usize>,
    /// D131 : la largeur de la condition `{?≤…}` dont on écrit la branche « sinon » : celle que remplit `{R⇥SÉP}`.
    fill_width: std::cell::Cell<Option<usize>>,
    depth: RefCell<usize>,
}

impl<'t> Renderer<'t, Takalaya> {
    /// new — À quoi ça sert : préparer l'écriture d'un fichier (ou d'un nœud hors fichier) telle qu'une version la voit.
    /// Exemple : `Renderer::new(t, Some(dates), Some(v), false)` ; `.render_file()` rend le texte de `dates.py` vu par `v`.
    /// Ce qu'elle fait : le pli de la version, ses remplacements (et leur miroir : nœud neuf → ancien, parents reconstruits
    /// compris), ses textes ; puis `with_version` (render.rs, générique sur la base).
    pub(crate) fn new(t: &'t Takalaya, file: Option<NodeId>, version_id: Option<VersionId>, rules_only: bool) -> Result<Renderer<'t, Takalaya>, TakalayaError> {
        match version_id {
            Some(version_id) => {
                let data = t.version_render_data(version_id)?;
                let fold = t.version_reader(version_id)?;
                Renderer::with_version(t, file, rules_only, Some(fold), data.replacements, data.texts, data.rebuilt, data.touched)
            }
            None => Renderer::without_version(t, file, rules_only),
        }
    }
}

impl<'t, B: RenderBase> Renderer<'t, B> {
    /// without_version — À quoi ça sert (D133) : préparer l'écriture d'un nœud tel que la base le garde, sans version : la seule forme
    /// qu'une archive connaît (elle est en lecture seule).
    /// Exemple : `Renderer::without_version(&vue, None, true)?.render_alone(fait)` rend la ligne d'un fait par son gabarit, lue dans
    /// le fichier mappé ; la même que `Renderer::new(&t, None, None, true)` sur la base chargée.
    /// Ce qu'elle fait : `with_version` sans pli, sans remplacement, sans texte, sans nœud touché.
    pub(crate) fn without_version(base: &'t B, file: Option<NodeId>, rules_only: bool) -> Result<Renderer<'t, B>, TakalayaError> {
        Renderer::with_version(base, file, rules_only, None, FxHashMap::default(), FxHashMap::default(), Vec::new(), FxHashSet::default())
    }

    /// with_version — Ce qu'elle fait : le moteur prêt à écrire : le miroir des remplacements (nœud neuf → ancien, parents reconstruits
    /// compris) ; puis, pour un fichier, les éditions : chaque ancien nœud remplacé, et chaque nœud touché par la version dont le
    /// gabarit lu sur la base et sur la version ne donne pas la même suite (D89 point 4).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn with_version(
        base: &'t B,
        file: Option<NodeId>,
        rules_only: bool,
        fold: Option<Fold<'t, B::Reader>>,
        replacements: FxHashMap<NodeId, NodeId>,
        texts: FxHashMap<NodeId, Box<str>>,
        rebuilt: Vec<(NodeId, NodeId)>,
        touched: FxHashSet<NodeId>,
    ) -> Result<Renderer<'t, B>, TakalayaError> {
        let mut origins: FxHashMap<NodeId, NodeId> = FxHashMap::default();
        for (&old_node_id, &new_node_id) in &replacements {
            origins.insert(new_node_id, old_node_id);
        }
        let mut rebuilt_origins: FxHashMap<NodeId, NodeId> = FxHashMap::default();
        for &(old_node_id, rebuilt_node_id) in &rebuilt {
            origins.entry(rebuilt_node_id).or_insert(old_node_id);
            rebuilt_origins.entry(rebuilt_node_id).or_insert(old_node_id);
        }
        let source = file.and_then(|file_node_id| base.source(file_node_id)).unwrap_or("");
        let mut renderer = Renderer {
            base,
            memory: base.reader(),
            fold,
            rules_only,
            file,
            source,
            replacements,
            origins,
            rebuilt_origins,
            texts,
            dirty: FxHashSet::default(),
            edits: Vec::new(),
            active: RefCell::new(Vec::new()),
            templates: RefCell::new(FxHashMap::default()),
            targets: RefCell::new(FxHashMap::default()),
            generals: RefCell::new(FxHashMap::default()),
            contexts: RefCell::new(FxHashMap::default()),
            parent_traces: RefCell::new(FxHashMap::default()),
            width: source.lines().map(|line| line.chars().count()).max(),
            fill_width: std::cell::Cell::new(None),
            depth: RefCell::new(0),
        };
        if !rules_only && file.is_some() {
            let mut edits: Vec<(u32, u32, NodeId)> = Vec::new();
            for &old_node_id in renderer.replacements.keys().chain(renderer.texts.keys()) {
                if let Some((start, end)) = renderer.span_in_file(old_node_id) {
                    edits.push((start, end, old_node_id));
                }
            }
            let mut candidates: Vec<NodeId> = touched.into_iter().collect();
            candidates.sort_unstable();
            let mut dirty = FxHashSet::default();
            for candidate_node_id in candidates {
                if renderer.replacements.contains_key(&candidate_node_id) {
                    continue;
                }
                if let Some((start, end)) = renderer.span_in_file(candidate_node_id)
                    && renderer.is_dirty(candidate_node_id)?
                {
                    dirty.insert(candidate_node_id);
                    edits.push((start, end, candidate_node_id));
                }
            }
            edits.sort_by(|left, right| left.0.cmp(&right.0).then(right.1.cmp(&left.1)).then(right.2.cmp(&left.2)));
            edits.dedup();
            renderer.dirty = dirty;
            renderer.edits = edits;
        }
        Ok(renderer)
    }

    fn reader(&self, side: Side) -> &dyn Read {
        match (side, &self.fold) {
            (Side::Version, Some(fold)) => fold,
            _ => self.memory,
        }
    }

    /// side — Ce qu'elle fait : le côté des nœuds neufs : la version s'il y en a une.
    fn side(&self) -> Side {
        if self.fold.is_some() { Side::Version } else { Side::Base }
    }

    /// span_in_file — Ce qu'elle fait : l'étendue d'un nœud dans le texte de la base de ce fichier, ou rien.
    fn span_in_file(&self, node_id: NodeId) -> Option<(u32, u32)> {
        let file_node_id = self.file?;
        match self.base.span(node_id) {
            Some((span_file_node_id, start, end)) if span_file_node_id == file_node_id && (end as usize) <= self.source.len() => Some((start, end)),
            _ => None,
        }
    }

    /// final_replacement — Ce qu'elle fait : le dernier remplaçant d'une chaîne de remplacements (A → B, B → C : C), ou rien.
    fn final_replacement(&self, node_id: NodeId) -> Option<NodeId> {
        let mut current_node_id = node_id;
        for _ in 0..GUARD {
            match self.replacements.get(&current_node_id) {
                Some(&next_node_id) if next_node_id != current_node_id && next_node_id != node_id => current_node_id = next_node_id,
                _ => break,
            }
        }
        if current_node_id == node_id { None } else { Some(current_node_id) }
    }

    /// base_key — Ce qu'elle fait : le nœud de la base qu'un nœud de la version remplace (remplacement ou parent reconstruit, en
    /// chaîne), ou lui-même.
    fn base_key(&self, node_id: NodeId) -> NodeId {
        let mut current_node_id = node_id;
        for _ in 0..GUARD {
            if self.span_in_file(current_node_id).is_some() {
                return current_node_id;
            }
            match self.origins.get(&current_node_id) {
                Some(&old_node_id) if old_node_id != current_node_id => current_node_id = old_node_id,
                _ => return current_node_id,
            }
        }
        current_node_id
    }

    // ════ les gabarits et les parties ════

    /// template_of — À quoi ça sert : le gabarit du type d'un nœud, lu (et ses noms résolus) une fois par type.
    /// Exemple : le gabarit de `renvoi` pour un `return` ; rien pour une notion (`«n»`, un nombre) ou un nœud sans type.
    /// Ce qu'elle fait : `type_of` ; la résolution des règles (D81 : le plus proche gagne) ; le nom de la notion du gabarit ;
    /// `compile_template` dans le schéma du type.
    fn template_of(&self, node_id: NodeId, side: Side) -> Result<Option<Rc<Template>>, TakalayaError> {
        let reader = self.reader(side);
        let Some(type_node_id) = type_of(reader, node_id) else { return Ok(None) };
        if let Some(cached) = self.templates.borrow().get(&(type_node_id, side)) {
            return Ok(cached.clone());
        }
        let template_node_id = match side {
            Side::Base => self.base.resolved_template(type_node_id),
            Side::Version => resolve(reader, type_node_id).template,
        };
        let template = match template_node_id.and_then(|template_node_id| self.base.name(template_node_id)) {
            Some(text) => Some(Rc::new(compile_template(self.base, type_node_id, text).map_err(|message| {
                TakalayaError::Schema(SchemaError::BadTemplate { anchor: type_node_id, message })
            })?)),
            None => None,
        };
        self.templates.borrow_mut().insert((type_node_id, side), template.clone());
        Ok(template)
    }

    /// general_of — Ce qu'elle fait : (rôle général, rang) d'un rôle : `argument#2` → (argument, 2) ; `fonction` → (fonction, 0).
    fn general_of(&self, role_node_id: NodeId) -> (NodeId, f64) {
        if let Some(&known) = self.generals.borrow().get(&role_node_id) {
            return known;
        }
        let general_node_id = general_role(self.memory, role_node_id);
        let rank = if general_node_id == role_node_id { 0.0 } else { self.memory.numeric(role_node_id).unwrap_or(0.0) };
        self.generals.borrow_mut().insert(role_node_id, (general_node_id, rank));
        (general_node_id, rank)
    }

    /// targets_of — À quoi ça sert : les parties d'un nœud par rôle général : celles d'un composé, ou les liens comptés d'un calque
    /// (D62 : les parties d'un calque sont des liens), compte > 0.
    /// Exemple : `est_date` (calque) → {paramètre: [(1, base)], corps: [(1, docstring), (2, return)], nom: [(0, «est_date»)]…}.
    fn targets_of(&self, node_id: NodeId, side: Side) -> Rc<Targets> {
        if let Some(cached) = self.targets.borrow().get(&(node_id, side)) {
            return cached.clone();
        }
        let reader = self.reader(side);
        let pairs: Vec<(NodeId, NodeId)> = if reader.is_compound(node_id) {
            reader.parts(node_id)
        } else {
            // les liens comptés d'un calque : ses parties (D62), sans les projections des composés qui le contiennent (un calque partie
            // d'un composé reçoit `calque →rôle→ tête` : une lambda en valeur d'une affectation a `valeur→ affectation`) — une tête
            // est un type du schéma, une partie ne l'est jamais
            reader
                .links_typed(node_id)
                .into_iter()
                .filter(|&(_, target_node_id, count)| count > 0 && !is_schema_type(reader, target_node_id))
                .map(|(role_node_id, target_node_id, _)| (role_node_id, target_node_id))
                .collect()
        };
        let mut targets: Targets = FxHashMap::default();
        for (role_node_id, target_node_id) in pairs {
            let (general_node_id, rank) = self.general_of(role_node_id);
            targets.entry(general_node_id).or_default().push((rank, target_node_id));
        }
        for list in targets.values_mut() {
            list.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(std::cmp::Ordering::Equal).then(left.1.cmp(&right.1)));
        }
        let targets = Rc::new(targets);
        self.targets.borrow_mut().insert((node_id, side), targets.clone());
        targets
    }

    /// role_targets — Ce qu'elle fait : les cibles (rang, nœud) qu'un rôle du gabarit désigne dans un cadre : un rôle du nœud,
    /// l'élément courant, la partie de même rang.
    fn role_targets(&self, role: RoleRef, frame: &Frame, subject_node_id: NodeId) -> Vec<(f64, NodeId)> {
        match role {
            RoleRef::Current => frame.element.map(|(node_id, rank)| vec![(rank, node_id)]).unwrap_or_default(),
            RoleRef::SameRank(general_node_id) => {
                let Some((_, rank)) = frame.element else { return Vec::new() };
                self.targets_of(subject_node_id, frame.side)
                    .get(&general_node_id)
                    .map(|list| list.iter().filter(|&&(target_rank, _)| target_rank == rank).copied().collect())
                    .unwrap_or_default()
            }
            RoleRef::Role(general_node_id) => self.targets_of(subject_node_id, frame.side).get(&general_node_id).cloned().unwrap_or_default(),
        }
    }

    /// slot_targets — Ce qu'elle fait : les cibles de la première alternative présente d'une partie.
    fn slot_targets(&self, slot: &Slot, frame: &Frame) -> Vec<(f64, NodeId)> {
        for &role in &slot.alternatives {
            let targets = self.role_targets(role, frame, frame.node);
            if !targets.is_empty() {
                return targets;
            }
        }
        Vec::new()
    }

    /// path_targets — Ce qu'elle fait : les cibles d'un chemin de condition (`objet.attribut:sorte`), depuis le nœud, l'élément, ou un
    /// voisin.
    fn path_targets(&self, path: &[RoleRef], sibling: Sibling, frame: &Frame) -> Vec<NodeId> {
        let subject_node_id = match sibling {
            Sibling::Own => Some(frame.node),
            Sibling::Previous => frame.ctx.previous,
            Sibling::Next => frame.ctx.next,
        };
        let Some(subject_node_id) = subject_node_id else { return Vec::new() };
        if path.is_empty() {
            return vec![subject_node_id]; // le sujet lui-même : `{?←~ligne_vide}` lit le type du voisin, `{?←!}` son absence (D106)
        }
        let mut current: Vec<NodeId> = Vec::new();
        for (index, &role) in path.iter().enumerate() {
            let from_node_id = if index == 0 {
                subject_node_id
            } else {
                match current.first() {
                    Some(&node_id) => node_id,
                    None => return Vec::new(),
                }
            };
            let sub_frame = Frame { node: from_node_id, ..frame.clone() };
            current = self.role_targets(role, &sub_frame, from_node_id).into_iter().map(|(_, node_id)| node_id).collect();
        }
        current
    }

    fn evaluate(&self, condition: &[Vec<Term>], frame: &Frame) -> bool {
        condition.iter().any(|conjunction| conjunction.iter().all(|term| self.evaluate_term(term, frame)))
    }

    fn evaluate_term(&self, term: &Term, frame: &Frame) -> bool {
        let name_is = |targets: &[NodeId], value: &str| targets.first().and_then(|&node_id| self.base.name(node_id)).is_some_and(|name| name == value);
        match &term.kind {
            TermKind::Present(path) => !self.path_targets(path, term.sibling, frame).is_empty(),
            TermKind::Absent(path) => self.path_targets(path, term.sibling, frame).is_empty(),
            TermKind::Equals(path, value) => name_is(&self.path_targets(path, term.sibling, frame), value),
            TermKind::Differs(path, value) => !name_is(&self.path_targets(path, term.sibling, frame), value),
            TermKind::Count(path, count) => self.path_targets(path, term.sibling, frame).len() == *count,
            TermKind::TypeIs(path, expected_type_node_id) => {
                let targets = self.path_targets(path, term.sibling, frame);
                targets.len() == 1
                    && type_of(self.reader(frame.side), targets[0]).is_some_and(|type_node_id| is_a_type(self.memory, type_node_id, *expected_type_node_id))
            }
            TermKind::Mode(mode) => match term.sibling {
                Sibling::Own => frame.ctx.mode.as_deref() == Some(mode.as_str()),
                _ => false,
            },
            TermKind::Fits(..) => true,
        }
    }

    /// own_precedence — Ce qu'elle fait : la priorité du nœud que son gabarit déclare (`{#…}`), conditions évaluées, avant d'écrire :
    /// de quoi savoir s'il faut l'entourer de parenthèses.
    fn own_precedence(&self, pieces: &[Piece], frame: &Frame) -> Option<u32> {
        for piece in pieces {
            match piece {
                Piece::Prec(PrecDecl::Fixed(number)) => return Some(*number),
                Piece::Prec(PrecDecl::ByRole(role, table)) => {
                    let targets = self.role_targets(*role, frame, frame.node);
                    let name = targets.first().and_then(|&(_, node_id)| self.base.name(node_id));
                    return name.and_then(|name| table.iter().find(|(value, _)| value == name).map(|&(_, number)| number));
                }
                Piece::Cond(condition, then_pieces, else_pieces) => {
                    let branch = if self.evaluate(condition, frame) { then_pieces } else { else_pieces };
                    if let Some(number) = self.own_precedence(branch, frame) {
                        return Some(number);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// group_present — Ce qu'elle fait : un groupe `[ … ]` s'écrit si chaque partie qu'il nomme directement a une cible.
    fn group_present(&self, pieces: &[Piece], frame: &Frame) -> bool {
        pieces.iter().all(|piece| match piece {
            Piece::Slot(slot) => !self.slot_targets(slot, frame).is_empty(),
            _ => true,
        })
    }

    /// line_indent — Ce qu'elle fait : les blancs du début de la ligne du texte source où se trouve l'octet `position`.
    fn line_indent(&self, position: u32) -> String {
        let bytes = self.source.as_bytes();
        let position = (position as usize).min(bytes.len());
        let line_start = bytes[..position].iter().rposition(|&byte| byte == b'\n').map(|at| at + 1).unwrap_or(0);
        let indent_length = bytes[line_start..position].iter().take_while(|&&byte| byte == b' ' || byte == b'\t').count();
        self.source[line_start..line_start + indent_length].to_string()
    }

    /// starts_line — Ce qu'elle fait : vrai si l'octet `position` est le premier caractère non blanc de sa ligne.
    fn starts_line(&self, position: u32) -> bool {
        let bytes = self.source.as_bytes();
        let position = (position as usize).min(bytes.len());
        let line_start = bytes[..position].iter().rposition(|&byte| byte == b'\n').map(|at| at + 1).unwrap_or(0);
        bytes[line_start..position].iter().all(|&byte| byte == b' ' || byte == b'\t')
    }

    /// block_indent — Ce qu'elle fait : l'indentation des éléments d'un bloc : celle d'un élément existant qui commence sa ligne et qui
    /// était déjà dans ce nœud dans la base (le texte fait foi : 2 espaces ou une tabulation restent ce qu'ils sont), sinon l'indentation
    /// reçue plus celle du gabarit. D121 : un élément venu d'ailleurs (une instruction rangée dans le `sinon` neuf d'un `si` neuf) garde
    /// l'indentation de son ancienne place ; elle ne vaut pas pour son nouveau bloc.
    fn block_indent(&self, targets: &[(f64, NodeId)], frame: &Frame, step: &str, mode: &Option<String>) -> String {
        if !self.rules_only {
            let parent_key = self.base_key(frame.node);
            let parent_span = self.span_in_file(parent_key);
            let base_parts = self.targets_of(parent_key, Side::Base);
            for &(_, node_id) in targets {
                let key_node_id = self.base_key(node_id);
                // D126 : un élément écrit dans un autre mode dans la source (un `elif`, à l'indentation de son parent) ne dit pas
                // l'indentation du bloc ; ni un nœud de la base qui n'était pas une partie de ce nœud (un `if` intérieur que remplace
                // le `if` neuf du corps : son indentation est celle de son ancien bloc)
                if let Some((start, end)) = self.span_in_file(key_node_id)
                    && parent_span.is_some_and(|(parent_start, parent_end)| parent_start <= start && end <= parent_end)
                    && self.starts_line(start)
                    && base_parts.values().flatten().any(|&(_, part_node_id)| part_node_id == key_node_id)
                    && (!self.template_of(key_node_id, Side::Base).ok().flatten().is_some_and(|template| template.reads_context)
                        || self.context_of(key_node_id).is_ok_and(|base_ctx| base_ctx.mode == *mode))
                {
                    // D126 : le parent écrit ailleurs que dans la source (un `elif` devenu le `if` d'un bloc `else:`) : l'indentation de
                    // l'élément suit celle du parent
                    let element_indent = self.line_indent(start);
                    if let Some((parent_start, _)) = parent_span {
                        let parent_indent = self.line_indent(parent_start);
                        if parent_indent != frame.ctx.indent && element_indent.starts_with(&parent_indent) {
                            return format!("{}{}", frame.ctx.indent, &element_indent[parent_indent.len()..]);
                        }
                    }
                    return element_indent;
                }
            }
        }
        format!("{}{}", frame.ctx.indent, step)
    }

    fn child_prec(&self, spec: PrecSpec, frame: &Frame, index: usize) -> u32 {
        match spec {
            PrecSpec::Default => frame.default_prec,
            PrecSpec::Absolute(number) => number,
            PrecSpec::AbsolutePlusIndex(number) => number + index as u32,
            PrecSpec::Own(offset) => frame.own_prec.unwrap_or(0) + offset,
            PrecSpec::OwnPlusIndex => frame.own_prec.unwrap_or(0) + index as u32,
        }
    }

    // ════ l'interprète ════

    /// run — À quoi ça sert : écrire les morceaux d'un gabarit pour le nœud du cadre, dans le texte ou dans la suite de morceaux.
    /// Ce qu'elle fait : le texte recopié, `\n` en saut et indentation, les groupes et les conditions évalués, chaque partie écrite par
    /// `emit` (le rendu de l'enfant, ou un morceau de la suite).
    fn run(&self, pieces: &[Piece], frame: &mut Frame, sink: &mut Sink) -> Result<(), TakalayaError> {
        for piece in pieces {
            if sink.stopped() {
                return Ok(());
            }
            match piece {
                Piece::Text(text) => sink.text(text),
                Piece::Fill => {
                    sink.text("\n");
                    let indent = frame.ctx.indent.clone();
                    sink.text(&indent);
                }
                Piece::Newline => sink.text("\n"),
                Piece::OwnName => {
                    if let Some(name) = self.base.name(frame.node) {
                        sink.text(name);
                    }
                }
                Piece::DefaultContext(number) => frame.default_prec = *number,
                Piece::Align => {
                    if let Sink::Render(out) = sink {
                        frame.align = Some(out.column());
                    }
                }
                Piece::Prec(_) => {}
                Piece::Group(inner) => {
                    if self.group_present(inner, frame) {
                        self.run(inner, frame, sink)?;
                    }
                }
                Piece::Cond(condition, then_pieces, else_pieces) => {
                    if let Some((limit, at_least)) = fits_limit(condition)
                        && let Sink::Render(out) = sink
                        && !out.prefix_only
                    {
                        // D131 : la branche « alors » écrite à sa place ; retirée (et la branche « sinon » écrite) si une de ses lignes ne
                        // tient pas
                        let limit = match (limit, at_least) {
                            (Some(width), true) => Some(self.width.unwrap_or(0).max(width as usize)),
                            (Some(width), false) => Some(width as usize),
                            (None, _) => self.width,
                        };
                        let (text_len, records_len, segments_len, column) = (out.text.len(), out.records.len(), out.segments.len(), out.column());
                        let mut trial_frame = frame.clone();
                        self.run(then_pieces, &mut trial_frame, &mut Sink::Render(out))?;
                        let fits_here = limit.is_none_or(|limit| fits_from(&out.text[text_len..], column, limit));
                        if !fits_here {
                            out.text.truncate(text_len);
                            out.records.truncate(records_len);
                            out.segments.truncate(segments_len);
                            let previous = self.fill_width.replace(limit);
                            let result = self.run(else_pieces, frame, sink);
                            self.fill_width.set(previous);
                            result?;
                        }
                        continue;
                    }
                    let branch = if self.evaluate(condition, frame) { then_pieces } else { else_pieces };
                    self.run(branch, frame, sink)?;
                }
                Piece::Slot(slot) => self.run_slot(slot, frame, sink)?,
            }
        }
        Ok(())
    }

    fn run_slot(&self, slot: &Slot, frame: &mut Frame, sink: &mut Sink) -> Result<(), TakalayaError> {
        let targets = self.slot_targets(slot, frame);
        if targets.is_empty() {
            return Ok(());
        }
        let (default_prec, own_prec) = (frame.default_prec, frame.own_prec);
        let prec_of = |index: usize| match slot.prec {
            PrecSpec::Default => default_prec,
            PrecSpec::Absolute(number) => number,
            PrecSpec::AbsolutePlusIndex(number) => number + index as u32,
            PrecSpec::Own(offset) => own_prec.unwrap_or(0) + offset,
            PrecSpec::OwnPlusIndex => own_prec.unwrap_or(0) + index as u32,
        };
        let child_ctx = |indent: &str, index: usize, previous: Option<NodeId>, next: Option<NodeId>| Ctx {
            indent: indent.to_string(),
            mode: slot.mode.clone(),
            prec: prec_of(index),
            previous,
            next,
        };
        let neighbours = |position: usize| -> (Option<NodeId>, Option<NodeId>) {
            let previous = if position > 0 { Some(targets[position - 1].1) } else { None };
            let next = targets.get(position + 1).map(|&(_, node_id)| node_id);
            (previous, next)
        };
        let frame_indent = frame.ctx.indent.clone();
        match &slot.form {
            Form::Single => {
                let ctx = child_ctx(&frame_indent, 1, None, None);
                self.emit(targets[0].1, frame.side, &ctx, sink)?;
            }
            Form::List(separator) => {
                for (position, &(_, node_id)) in targets.iter().enumerate() {
                    if position > 0 {
                        self.run(separator, frame, sink)?;
                    }
                    let (previous, next) = neighbours(position);
                    let ctx = child_ctx(&frame_indent, position + 1, previous, next);
                    self.emit(node_id, frame.side, &ctx, sink)?;
                }
            }
            Form::Block(step) => {
                let indent = self.block_indent(&targets, frame, step, &slot.mode);
                for (position, &(_, node_id)) in targets.iter().enumerate() {
                    let (previous, next) = neighbours(position);
                    let ctx = child_ctx(&indent, position + 1, previous, next);
                    self.emit(node_id, frame.side, &ctx, sink)?;
                }
            }
            Form::Each(template, separator) => {
                for (position, &(rank, node_id)) in targets.iter().enumerate() {
                    if position > 0 {
                        self.run(separator, frame, sink)?;
                    }
                    let (previous, next) = neighbours(position);
                    let element_ctx = Ctx { previous, next, ..frame.ctx.clone() };
                    let mut element_frame = Frame { ctx: &element_ctx, element: Some((node_id, rank)), ..frame.clone() };
                    self.run_each(template, &mut element_frame, sink, slot, position + 1)?;
                }
            }
            Form::Fill(separator) => {
                // D131 : remplir la ligne ; un élément qui dépasse la largeur va à la ligne, sous la colonne notée par `{⇤}`
                let (limit, align) = (self.fill_width.get(), frame.align);
                for (position, &(_, node_id)) in targets.iter().enumerate() {
                    let (previous, next) = neighbours(position);
                    let ctx = child_ctx(&frame_indent, position + 1, previous, next);
                    let (Sink::Render(out), Some(limit), Some(align)) = (&mut *sink, limit, align) else {
                        if position > 0 {
                            self.run(separator, frame, sink)?;
                        }
                        self.emit(node_id, frame.side, &ctx, sink)?;
                        continue;
                    };
                    let mut glue = Out::new(false);
                    if position > 0 {
                        self.run(separator, frame, &mut Sink::Render(&mut glue))?;
                    }
                    let mut element = Out::at_column(out.recording, out.column() + glue.text.chars().count());
                    self.emit(node_id, frame.side, &ctx, &mut Sink::Render(&mut element))?;
                    let first_line = element.text.split('\n').next().unwrap_or("").chars().count();
                    if position > 0 && out.column() + glue.text.chars().count() + first_line > limit {
                        out.push(glue.text.trim_end());
                        out.push("\n");
                        out.push(&" ".repeat(align));
                        element.column_base = align;
                    } else {
                        out.push(&glue.text);
                    }
                    out.append(element);
                }
            }
            Form::Lines(step, separator) => {
                // D131 : chaque élément sur sa ligne, un pas plus loin que le nœud
                let indent = format!("{frame_indent}{step}");
                for (position, &(_, node_id)) in targets.iter().enumerate() {
                    if position > 0 {
                        self.run(separator, frame, sink)?;
                    }
                    sink.text("\n");
                    sink.text(&indent);
                    let (previous, next) = neighbours(position);
                    let ctx = child_ctx(&indent, position + 1, previous, next);
                    self.emit(node_id, frame.side, &ctx, sink)?;
                }
            }
            Form::Repeat(text) => {
                let count = self.reader(frame.side).numeric(targets[0].1).or_else(|| self.base.name(targets[0].1).and_then(|name| name.parse().ok())).unwrap_or(0.0);
                for _ in 0..(count.max(0.0) as usize).min(GUARD) {
                    sink.text(text);
                }
            }
        }
        Ok(())
    }

    /// run_each — Ce qu'elle fait : le sous-gabarit d'un élément ; `{.}` y écrit l'élément avec la priorité de la partie englobante si
    /// la sienne n'est pas donnée.
    fn run_each(&self, pieces: &[Piece], frame: &mut Frame, sink: &mut Sink, outer: &Slot, index: usize) -> Result<(), TakalayaError> {
        for piece in pieces {
            if sink.stopped() {
                return Ok(());
            }
            match piece {
                Piece::Slot(slot) if slot.alternatives == [RoleRef::Current] && slot.form == Form::Single => {
                    let (node_id, _) = frame.element.expect("élément courant");
                    let spec = if slot.prec == PrecSpec::Default { outer.prec } else { slot.prec };
                    let ctx = Ctx {
                        indent: frame.ctx.indent.clone(),
                        mode: slot.mode.clone().or_else(|| outer.mode.clone()),
                        prec: self.child_prec(spec, frame, index),
                        previous: frame.ctx.previous,
                        next: frame.ctx.next,
                    };
                    self.emit(node_id, frame.side, &ctx, sink)?;
                }
                Piece::Group(inner) => {
                    if self.group_present(inner, frame) {
                        self.run_each(inner, frame, sink, outer, index)?;
                    }
                }
                Piece::Cond(condition, then_pieces, else_pieces) => {
                    let branch = if self.evaluate(condition, frame) { then_pieces } else { else_pieces };
                    self.run_each(branch, frame, sink, outer, index)?;
                }
                other => self.run(std::slice::from_ref(other), frame, sink)?,
            }
        }
        Ok(())
    }

    /// emit — Ce qu'elle fait : une partie : rendue (le texte de l'enfant), ou dans une suite de morceaux : une notion sans gabarit
    /// devient son nom ; un enfant, ses blancs de tête (lus par son gabarit) puis le morceau « partie ».
    fn emit(&self, node_id: NodeId, side: Side, ctx: &Ctx, sink: &mut Sink) -> Result<(), TakalayaError> {
        match sink {
            Sink::Render(out) => {
                // une partie existante écrite par son texte source sous un parent écrit par sa règle : son texte ne porte pas les blancs
                // que la règle met devant (le saut de ligne et l'indentation d'une instruction) ; on les écrit
                if self.rules_only || self.source_starts_blank(node_id) {
                    return self.render_node(node_id, ctx, out);
                }
                // D126 : un nœud existant que son parent écrit dans un autre mode que dans la source (un `elif` devenu `if`) : réécrit
                if let Some(child_out) = self.rewritten_for_context(node_id, ctx, out.recording)? {
                    let prefix = self.prefix_of(node_id, side, ctx)?;
                    out.push(&prefix);
                    out.append_trimmed(child_out);
                    return Ok(());
                }
                if !self.written_from_source(node_id) {
                    // D125 : un nœud existant réécrit (au plus près, remplacé, déplacé dans un calque neuf) : sa réécriture ne porte pas
                    // toujours ses blancs de tête (`hybrid` les laisse au texte du parent) ; on les écrit une fois, puis le rendu sans les
                    // siens — une méthode déplacée dans une classe neuve : `self.costumes = []` puis `\n\n    def addCostume…`
                    if self.span_in_file(self.base_key(node_id)).is_none() {
                        return self.render_node(node_id, ctx, out);
                    }
                    let prefix = self.prefix_of(node_id, side, ctx)?;
                    out.push(&prefix);
                    let mut child_out = Out::new(out.recording);
                    // à une autre indentation (une méthode sortie au fichier rangée dans une classe neuve) : ses lignes suivent (D122)
                    child_out.reindent = self.reindent_of(node_id, &prefix).or_else(|| out.reindent.clone());
                    self.render_node(node_id, ctx, &mut child_out)?;
                    out.append_trimmed(child_out);
                    return Ok(());
                }
                let prefix = self.prefix_of(node_id, side, ctx)?;
                out.push(&prefix);
                // D122 : la priorité que le parent écrit par sa règle lui donne (`(c == t) & r` : la comparaison existante, recopiée, entre
                // parenthèses) ; et un nœud sur plusieurs lignes écrit à une autre indentation que la sienne : ses lignes suivent
                let wrap = self.needs_parens(node_id, ctx)?;
                let reindent = self.reindent_of(node_id, &prefix);
                let previous = if reindent.is_some() { std::mem::replace(&mut out.reindent, reindent) } else { out.reindent.clone() };
                if wrap {
                    out.push("(");
                }
                let result = self.render_node(node_id, ctx, out);
                if wrap {
                    out.push(")");
                }
                out.reindent = previous;
                result
            }
            Sink::Trace(tokens) => {
                if self.is_leaf(node_id, side)? {
                    push_text(tokens, self.base.name(node_id).unwrap_or(""));
                    return Ok(());
                }
                let prefix = self.prefix_of(node_id, side, ctx)?;
                push_text(tokens, &prefix);
                tokens.push(Token::Child(node_id, ctx.clone()));
                Ok(())
            }
        }
    }

    /// rewritten_for_context — À quoi ça sert (D126) : un nœud existant, écrit par son texte source, que son parent écrit maintenant
    /// dans un autre contexte que celui de la source : un autre mode (un `si` écrit `elif` dans le `sinon` de son parent, devenu une
    /// instruction du corps : `if`), d'autres voisins (le paramètre `b=1` écrit `*, b=1` comme premier mot-clé seul, qui ne l'est plus
    /// quand `c` est ajouté avant lui). Recopier sa source écrirait `elif`, `*, `. Rend sa réécriture au plus près dans le contexte
    /// reçu (la base lue dans son ancien contexte), ou son gabarit ; rien si son gabarit donne la même suite dans les deux contextes
    /// (aux blancs de tête près : ils sont dans le texte du parent).
    fn rewritten_for_context(&self, node_id: NodeId, ctx: &Ctx, recording: bool) -> Result<Option<Out>, TakalayaError> {
        if self.rules_only || !self.written_from_source(node_id) || self.source_starts_blank(node_id) {
            return Ok(None);
        }
        let key_node_id = self.base_key(node_id);
        if self.active.borrow().contains(&key_node_id) || !self.template_of(key_node_id, Side::Base)?.is_some_and(|template| template.reads_context) {
            return Ok(None);
        }
        let base_ctx = self.context_of(key_node_id)?;
        if base_ctx.mode == ctx.mode && base_ctx.previous == ctx.previous.map(|n| self.base_key(n)) && base_ctx.next == ctx.next.map(|n| self.base_key(n)) {
            return Ok(None);
        }
        let indent = ctx.indent.clone();
        let (Some(base_tokens), Some(version_tokens)) = (
            self.trace(key_node_id, Side::Base, &Ctx { indent: indent.clone(), ..base_ctx })?,
            self.trace(node_id, Side::Version, &Ctx { indent, ..ctx.clone() })?,
        ) else {
            return Ok(None);
        };
        if self.same_tokens(&base_tokens, &version_tokens) {
            return Ok(None);
        }
        let mut child_out = Out::new(recording);
        // à une autre indentation (`elif` au niveau du parent → `if` dans le bloc `else:`) : les lignes recopiées suivent (D122)
        child_out.reindent = self.reindent_of(node_id, &self.prefix_of(node_id, Side::Version, ctx)?);
        self.active.borrow_mut().push(key_node_id);
        let done = self.hybrid(key_node_id, node_id, ctx, &mut child_out);
        self.active.borrow_mut().pop();
        if !done? {
            child_out = Out::new(recording);
            self.render_rule(node_id, Side::Version, ctx, &mut child_out)?;
        }
        Ok(Some(child_out))
    }

    /// same_tokens — Ce qu'elle fait : deux suites de gabarit égales, aux blancs de tête près, les parties comparées par le nœud de la
    /// base qu'elles remplacent.
    fn same_tokens(&self, left: &[Token], right: &[Token]) -> bool {
        left.len() == right.len()
            && left.iter().zip(right).enumerate().all(|(index, pair)| match pair {
                (Token::Text(a), Token::Text(b)) => if index == 0 { a.trim_start() == b.trim_start() } else { a == b },
                (Token::Child(a, _), Token::Child(b, _)) => self.base_key(*a) == self.base_key(*b),
                _ => false,
            })
    }

    /// needs_parens — Ce qu'elle fait (D122) : vrai si un nœud existant, recopié sous un parent écrit par sa règle, doit être entouré de
    /// parenthèses : sa priorité (son gabarit, lu sur la base) est sous celle que le parent lui donne, et son texte source n'est pas déjà
    /// entre parenthèses (`(a, b)` d'un n-uplet).
    fn needs_parens(&self, node_id: NodeId, ctx: &Ctx) -> Result<bool, TakalayaError> {
        let Some(template) = self.template_of(node_id, Side::Base)? else { return Ok(false) };
        let frame = Frame { node: node_id, side: Side::Base, ctx, default_prec: 0, own_prec: None, element: None, align: None };
        let Some(own_prec) = self.own_precedence(&template.pieces, &frame) else { return Ok(false) };
        if ctx.prec <= own_prec {
            return Ok(false);
        }
        let Some((start, end)) = self.span_in_file(self.base_key(node_id)) else { return Ok(false) };
        Ok(!wrapped_in_parens(&self.source[start as usize..end as usize]))
    }

    /// reindent_of — Ce qu'elle fait (D122) : l'indentation d'un nœud existant sur plusieurs lignes que le parent écrit ailleurs (le
    /// dernier morceau de blancs de `prefix`, après son saut de ligne) que là où il était (l'indentation de sa ligne dans la source), avec
    /// les étendues protégées : les feuilles sur plusieurs lignes qu'il contient (un littéral entre triples guillemets).
    fn reindent_of(&self, node_id: NodeId, prefix: &str) -> Option<Reindent> {
        let new = prefix.rsplit_once('\n')?.1.to_string();
        let (start, end) = self.span_in_file(self.base_key(node_id))?;
        let old = self.line_indent(start);
        if old == new || !self.source[start as usize..end as usize].contains('\n') {
            return None;
        }
        let mut protected = Vec::new();
        let mut stack = vec![self.base_key(node_id)];
        let mut seen = FxHashSet::default();
        while let Some(current_node_id) = stack.pop() {
            if !seen.insert(current_node_id) || seen.len() > GUARD * 16 {
                continue;
            }
            let targets = self.targets_of(current_node_id, Side::Base);
            let children: Vec<NodeId> = targets.values().flatten().map(|&(_, child_node_id)| child_node_id).filter(|&child_node_id| {
                self.span_in_file(child_node_id).is_some_and(|(child_start, child_end)| start <= child_start && child_end <= end)
            }).collect();
            if children.is_empty() && current_node_id != self.base_key(node_id)
                && let Some((leaf_start, leaf_end)) = self.span_in_file(current_node_id)
                && self.source[leaf_start as usize..leaf_end as usize].contains('\n')
            {
                protected.push((leaf_start, leaf_end));
            }
            stack.extend(children);
        }
        Some(Reindent { old, new, protected })
    }

    /// written_from_source — Ce qu'elle fait : vrai si `render_node` écrira ce nœud par son texte source tel quel (un nœud existant, ou
    /// un parent reconstruit par D78, ni remplacé, ni réécrit, sans texte donné).
    fn written_from_source(&self, node_id: NodeId) -> bool {
        if self.texts.contains_key(&node_id) {
            return false;
        }
        let key_node_id = self.base_key(node_id);
        (key_node_id == node_id || self.rebuilt_origins.contains_key(&node_id))
            && self.span_in_file(key_node_id).is_some()
            && self.final_replacement(key_node_id).is_none()
            && !self.dirty.contains(&key_node_id)
            && !self.texts.contains_key(&key_node_id)
    }

    /// source_starts_blank — Ce qu'elle fait : vrai si le texte source du nœud commence par un blanc : un nœud fait de blancs (les lignes
    /// vides d'un bloc, D107), dont le texte porte déjà ce que la règle mettrait devant lui.
    fn source_starts_blank(&self, node_id: NodeId) -> bool {
        self.span_in_file(self.base_key(node_id))
            .is_some_and(|(start, end)| end > start && self.source.as_bytes().get(start as usize).is_some_and(|byte| byte.is_ascii_whitespace()))
    }

    /// is_leaf — Ce qu'elle fait : une notion qu'on écrit par son nom (pas d'étendue dans ce fichier, pas de gabarit).
    fn is_leaf(&self, node_id: NodeId, side: Side) -> Result<bool, TakalayaError> {
        Ok(self.span_in_file(self.base_key(node_id)).is_none() && !self.texts.contains_key(&node_id) && self.template_of(node_id, side)?.is_none())
    }

    /// prefix_of — Ce qu'elle fait : les blancs que le gabarit d'un enfant écrit avant son premier caractère (le saut de ligne et
    /// l'indentation d'une instruction).
    fn prefix_of(&self, node_id: NodeId, side: Side, ctx: &Ctx) -> Result<String, TakalayaError> {
        if let Some(text) = self.texts.get(&node_id) {
            let leading = &text[..text.len() - text.trim_start().len()];
            if !leading.is_empty() {
                return Ok(leading.to_string()); // le texte donné porte ses blancs de tête (des lignes vides avant une instruction)
            }
        }
        let mut out = Out::prefix_mode();
        if self.template_of(node_id, side)?.is_some() {
            self.render_rule(node_id, side, ctx, &mut out)?;
        }
        Ok(out.text)
    }

    /// trace — À quoi ça sert (D89 point 4) : la suite (texte, partie, texte…) que le gabarit d'un nœud donne, lu d'un côté.
    /// Exemple : `est_date` sur la base : `def `, NOM, `(`, P1, `) -> `, RET, `:` + saut, CORPS1, saut, CORPS2.
    fn trace(&self, node_id: NodeId, side: Side, ctx: &Ctx) -> Result<Option<Vec<Token>>, TakalayaError> {
        let Some(template) = self.template_of(node_id, side)? else { return Ok(None) };
        let mut tokens = Vec::new();
        let mut frame = Frame { node: node_id, side, ctx, default_prec: 0, own_prec: None, element: None, align: None };
        frame.own_prec = self.own_precedence(&template.pieces, &frame);
        self.run(&template.pieces, &mut frame, &mut Sink::Trace(&mut tokens))?;
        Ok(Some(tokens))
    }

    /// render_rule — À quoi ça sert : écrire un nœud par son gabarit, entre parenthèses si la priorité que son parent lui donne
    /// dépasse la sienne (`ast.unparse`, `require_parens`).
    /// Exemple : `a + b` comme opérande gauche de `*` (contexte 14, priorité 13) : `(a + b)`.
    fn render_rule(&self, node_id: NodeId, side: Side, ctx: &Ctx, out: &mut Out) -> Result<(), TakalayaError> {
        let Some(template) = self.template_of(node_id, side)? else { return Err(TakalayaError::NoText(node_id)) };
        {
            let mut depth = self.depth.borrow_mut();
            *depth += 1;
            if *depth > GUARD {
                return Err(TakalayaError::NoText(node_id));
            }
        }
        let mut frame = Frame { node: node_id, side, ctx, default_prec: 0, own_prec: None, element: None, align: None };
        frame.own_prec = self.own_precedence(&template.pieces, &frame);
        let wrap = frame.own_prec.is_some_and(|own_prec| ctx.prec > own_prec);
        if wrap {
            out.push("(");
        }
        let start = out.len();
        let result = self.run(&template.pieces, &mut frame, &mut Sink::Render(out));
        out.record(node_id, start);
        if wrap {
            out.push(")");
        }
        *self.depth.borrow_mut() -= 1;
        result
    }

    // ════ le rendu d'un nœud (D89) ════

    /// render_node — À quoi ça sert : écrire un nœud tel que la version le voit.
    /// Ce qu'elle fait : 1. un texte donné par la version (`version_set_text`) ; 2. un nœud existant : son remplaçant s'il est
    /// remplacé, sa réécriture au plus près s'il a changé, sinon son texte source (éditions comprises) ; 3. un nœud neuf : son
    /// remplaçant, sinon son gabarit, sinon son nom ; sinon `NoText`.
    fn render_node(&self, node_id: NodeId, ctx: &Ctx, out: &mut Out) -> Result<(), TakalayaError> {
        if out.stopped {
            return Ok(());
        }
        let start = out.len();
        if let Some(text) = self.texts.get(&node_id) {
            out.push(text);
            out.record(node_id, start);
            return Ok(());
        }
        let active = self.active.borrow().contains(&node_id);
        if !self.rules_only
            && let Some((span_start, span_end)) = self.span_in_file(node_id)
        {
            if out.prefix_only && self.final_replacement(node_id).is_none() {
                out.copy(self.source, span_start, span_end); // les blancs de tête seulement : le texte source, sans ses éditions
                return Ok(());
            }
            if !active {
                if let Some(replacement_node_id) = self.final_replacement(node_id) {
                    self.active.borrow_mut().push(node_id);
                    let result = self.render_replacement(replacement_node_id, node_id, ctx, out);
                    self.active.borrow_mut().pop();
                    return result;
                }
                if self.dirty.contains(&node_id) {
                    self.active.borrow_mut().push(node_id);
                    let done = self.hybrid(node_id, node_id, ctx, out);
                    let result = match done {
                        Ok(true) => Ok(()),
                        Ok(false) => self.render_rule(node_id, Side::Version, ctx, out),
                        Err(error) => Err(error),
                    };
                    self.active.borrow_mut().pop();
                    return result;
                }
            }
            self.active.borrow_mut().push(node_id);
            let result = self.copy_with_edits(span_start, span_end, out);
            self.active.borrow_mut().pop();
            out.record(node_id, start);
            return result;
        }
        if !self.rules_only
            && let Some((file_node_id, span_start, span_end)) = self.base.span(node_id)
            && Some(file_node_id) != self.file
            && let Some(text) = self.base.source(file_node_id)
        {
            out.push(&text[span_start as usize..span_end as usize]);
            out.record(node_id, start);
            return Ok(());
        }
        if !active && let Some(replacement_node_id) = self.final_replacement(node_id) {
            self.active.borrow_mut().push(node_id);
            let result = self.render_node(replacement_node_id, ctx, out);
            self.active.borrow_mut().pop();
            return result;
        }
        if !self.rules_only
            && let Some(&old_node_id) = self.rebuilt_origins.get(&node_id)
            && self.span_in_file(old_node_id).is_some()
        {
            return self.render_node(old_node_id, ctx, out); // un parent reconstruit (D78) : le texte de l'ancien, éditions comprises
        }
        if self.template_of(node_id, self.side())?.is_some() {
            return self.render_rule(node_id, self.side(), ctx, out);
        }
        if let Some(name) = self.base.name(node_id) {
            out.push(name);
            out.record(node_id, start);
            return Ok(());
        }
        Err(TakalayaError::NoText(node_id))
    }

    /// render_replacement — Ce qu'elle fait : le texte du remplaçant d'un nœud existant : son texte donné, son étendue (du code
    /// déplacé), son nom (une notion), sa réécriture au plus près contre l'ancien (même type), sinon son gabarit.
    fn render_replacement(&self, replacement_node_id: NodeId, old_node_id: NodeId, ctx: &Ctx, out: &mut Out) -> Result<(), TakalayaError> {
        let start = out.len();
        if self.texts.contains_key(&replacement_node_id) || self.base.span(replacement_node_id).is_some() {
            return self.render_node(replacement_node_id, ctx, out);
        }
        let side = self.side();
        let template = self.template_of(replacement_node_id, side)?;
        if template.is_none() {
            if let Some(name) = self.base.name(replacement_node_id) {
                out.push(name);
                out.record(replacement_node_id, start);
                return Ok(());
            }
            return Err(TakalayaError::NoText(replacement_node_id));
        }
        let same_type = type_of(self.reader(side), replacement_node_id) == type_of(self.memory, old_node_id);
        // D125 : un nœud fait de blancs (une ligne vide) n'est pas réécrit au plus près : ses blancs de tête, rangés dans le texte de
        // son parent, sont tout son texte — les deux suites seraient vides et le texte source de l'ancien serait recopié
        if same_type && !self.source_starts_blank(old_node_id) && self.hybrid(old_node_id, replacement_node_id, ctx, out)? {
            return Ok(());
        }
        self.render_rule(replacement_node_id, side, ctx, out)
    }

    /// copy_with_edits — À quoi ça sert : recopier un morceau du texte source, chaque édition qu'il contient (un nœud remplacé, un
    /// nœud réécrit) écrite à sa place — l'épissure de D70, emboîtée.
    /// Ce qu'elle fait : les éditions de `[start, end)` par début croissant (la plus englobante d'abord), sauf celles qui chevauchent
    /// la précédente et celles en cours d'écriture ; le texte entre elles recopié.
    fn copy_with_edits(&self, start: u32, end: u32, out: &mut Out) -> Result<(), TakalayaError> {
        let mut cursor = start;
        let first = self.edits.partition_point(|&(edit_start, _, _)| edit_start < start);
        let mut index = first;
        while index < self.edits.len() {
            let (edit_start, edit_end, edit_node_id) = self.edits[index];
            index += 1;
            if edit_start >= end {
                break;
            }
            if edit_start < cursor || edit_end > end || self.active.borrow().contains(&edit_node_id) {
                continue;
            }
            out.copy(self.source, cursor, edit_start);
            let ctx = self.context_of(edit_node_id)?;
            self.render_node(edit_node_id, &ctx, out)?;
            cursor = edit_end;
        }
        out.copy(self.source, cursor, end);
        Ok(())
    }

    /// context_of — À quoi ça sert : le contexte d'un nœud existant réécrit au milieu du texte : la priorité et le mode que lui donne
    /// son parent, ses voisins, l'indentation de sa ligne.
    /// Ce qu'elle fait : les parents possibles (les composés qui l'ont en partie, les calques qui le lient) dont l'étendue l'englobe,
    /// le plus petit d'abord ; la suite du gabarit du parent sur la base ; le contexte de son morceau « partie ».
    fn context_of(&self, node_id: NodeId) -> Result<Ctx, TakalayaError> {
        if let Some(known) = self.contexts.borrow().get(&node_id) {
            return Ok(known.clone());
        }
        let Some((start, end)) = self.span_in_file(node_id) else { return Ok(Ctx::default()) };
        let indent = self.line_indent(start);
        // une garde contre la réentrée (le parent lu pour son contexte contient ce nœud) : le contexte de la ligne en attendant
        self.contexts.borrow_mut().insert(node_id, Ctx { indent: indent.clone(), ..Ctx::default() });
        let families = self.memory.layout().families;
        let mut parents: Vec<(u32, NodeId)> = Vec::new();
        for family in [families.structure, families.stats] {
            for (parent_node_id, _) in self.base.sources_all(node_id, family) {
                if parent_node_id == node_id {
                    continue;
                }
                if let Some((parent_start, parent_end)) = self.span_in_file(parent_node_id)
                    && parent_start <= start
                    && parent_end >= end
                {
                    parents.push((parent_end - parent_start, parent_node_id));
                }
            }
        }
        parents.sort_unstable();
        parents.dedup();
        let mut found = Ctx { indent: indent.clone(), ..Ctx::default() };
        for (_, parent_node_id) in parents {
            let known = self.parent_traces.borrow().get(&parent_node_id).cloned();
            let tokens = match known {
                Some(tokens) => tokens,
                None => {
                    let (parent_start, _) = self.span_in_file(parent_node_id).unwrap_or((0, 0));
                    let parent_ctx = Ctx { indent: self.line_indent(parent_start), ..Ctx::default() };
                    let tokens = self.trace(parent_node_id, Side::Base, &parent_ctx)?.map(Rc::new);
                    self.parent_traces.borrow_mut().insert(parent_node_id, tokens.clone());
                    tokens
                }
            };
            if let Some(tokens) = tokens
                && let Some(ctx) = tokens.iter().find_map(|token| match token {
                    Token::Child(child_node_id, ctx) if *child_node_id == node_id => Some(ctx.clone()),
                    _ => None,
                })
            {
                found = Ctx { indent: if ctx.indent.is_empty() { indent } else { ctx.indent.clone() }, ..ctx };
                break;
            }
        }
        self.contexts.borrow_mut().insert(node_id, found.clone());
        Ok(found)
    }

    /// is_dirty — À quoi ça sert (D89 point 4) : « la version a-t-elle changé les parties de ce nœud ? » : la suite de son gabarit
    /// sur la base et sur la version, les parties de la version ramenées au nœud de la base qu'elles remplacent.
    /// Exemple : `est_date` après l'ajout du lien paramètre#2 : vrai ; `est_annee` après le renommage de `n` (son `return` reconstruit
    /// par D78, le même nœud de la base) : faux.
    fn is_dirty(&self, node_id: NodeId) -> Result<bool, TakalayaError> {
        let Some((start, _)) = self.span_in_file(node_id) else { return Ok(false) };
        let ctx = Ctx { indent: self.line_indent(start), ..Ctx::default() };
        let (Some(base_tokens), Some(version_tokens)) = (self.trace(node_id, Side::Base, &ctx)?, self.trace(node_id, Side::Version, &ctx)?) else {
            return Ok(false);
        };
        if base_tokens.len() != version_tokens.len() {
            return Ok(true);
        }
        for (base_token, version_token) in base_tokens.iter().zip(&version_tokens) {
            let same = match (base_token, version_token) {
                (Token::Text(left), Token::Text(right)) => left == right,
                (Token::Child(left, _), Token::Child(right, _)) => *left == self.base_key(*right),
                _ => false,
            };
            if !same {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// hybrid — À quoi ça sert (D89 point 4) : réécrire au plus près un nœud dont les parties ont changé : son texte source gardé
    /// partout où rien n'a changé ; rend faux si ce n'est pas possible (pas de gabarit, une partie de la base sans étendue ou hors
    /// d'ordre), et l'appelant écrit alors le nœud par son gabarit.
    /// Ce qu'elle fait : les deux suites (base, version) ; les ancres = la plus longue suite commune des parties (une partie de la
    /// version vaut le nœud de la base qu'elle remplace) ; pour chaque morceau entre deux ancres : `emit_region` ; chaque ancre
    /// écrite par `render_node` (son texte source, ses propres éditions).
    fn hybrid(&self, base_node_id: NodeId, version_node_id: NodeId, ctx: &Ctx, out: &mut Out) -> Result<bool, TakalayaError> {
        let Some((node_start, node_end)) = self.span_in_file(base_node_id) else { return Ok(false) };
        let trace_ctx = Ctx { indent: self.line_indent(node_start), ..ctx.clone() };
        // D126 : la suite de la base est lue dans le contexte que la base donnait au nœud, son mode et ses voisins (un `si` écrit
        // `elif` dans la source, sorti du `sinon` de son parent : la base trace `elif `, la version `if ` ; le morceau qui diffère est
        // réécrit)
        let base_ctx = if self.template_of(base_node_id, Side::Base)?.is_some_and(|template| template.reads_context) {
            Ctx { indent: trace_ctx.indent.clone(), ..self.context_of(base_node_id)? }
        } else {
            trace_ctx.clone()
        };
        let (Some(mut base_tokens), Some(mut version_tokens)) =
            (self.trace(base_node_id, Side::Base, &base_ctx)?, self.trace(version_node_id, Side::Version, &trace_ctx)?)
        else {
            return Ok(false);
        };
        // les blancs de tête du nœud lui-même (le saut de ligne et l'indentation d'une instruction) sont dans le texte de son parent
        for tokens in [&mut base_tokens, &mut version_tokens] {
            if let Some(Token::Text(first)) = tokens.first_mut() {
                *first = first.trim_start().to_string();
            }
        }
        // les parties de la base : chacune une étendue, dans l'ordre du texte, dans le nœud
        let mut base_children: Vec<(usize, NodeId, u32, u32)> = Vec::new();
        let mut cursor = node_start;
        for (index, token) in base_tokens.iter().enumerate() {
            if let Token::Child(child_node_id, _) = token {
                let Some((child_start, child_end)) = self.span_in_file(*child_node_id) else { return Ok(false) };
                if child_start < cursor || child_end > node_end {
                    return Ok(false);
                }
                cursor = child_end;
                base_children.push((index, *child_node_id, child_start, child_end));
            }
        }
        let version_children: Vec<(usize, NodeId)> = version_tokens
            .iter()
            .enumerate()
            .filter_map(|(index, token)| match token {
                Token::Child(child_node_id, _) => Some((index, self.base_key(*child_node_id))),
                _ => None,
            })
            .collect();
        // D121 : le texte source entre deux parties consécutives de la base, pour chaque texte du gabarit (`, ` → `,\n    ` dans une
        // liste écrite sur plusieurs lignes) : la forme qu'un séparateur écrit par le gabarit prend dans ce nœud
        let mut separators: Vec<(u32, String, String)> = Vec::new();
        for pair in base_children.windows(2) {
            let ((index_a, node_a, _, end_a), (index_b, node_b, start_b, _)) = (pair[0], pair[1]);
            if index_b == index_a + 2
                && let Token::Text(text) = &base_tokens[index_a + 1]
                && !self.source_starts_blank(node_a)
                && !self.source_starts_blank(node_b)
            {
                // seulement une forme du même texte (les mêmes caractères, aux blancs près) : entre `self` et `*args`, la source dit
                // `, *` (l'étoile est dans la règle du paramètre, hors de son étendue) — ce n'est pas la forme de `, `
                let form = &self.source[end_a as usize..start_b as usize];
                if same_but_blanks(form, text) {
                    separators.push((end_a, text.clone(), form.to_string()));
                }
            }
        }
        let anchors = longest_common(&base_children.iter().map(|&(_, node_id, _, _)| node_id).collect::<Vec<_>>(), &version_children.iter().map(|&(_, node_id)| node_id).collect::<Vec<_>>());
        // D126 : un nœud sans partie (un littéral) n'a que le texte de ses attributs : réécrit à une autre indentation, ce texte ne bouge
        // pas (le contenu d'une chaîne sur plusieurs lignes)
        let saved_reindent = if base_children.is_empty() && version_children.is_empty() { out.reindent.take() } else { None };
        let start = out.len();
        let mut previous_base: Option<usize> = None; // indice dans base_children
        let mut previous_version: Option<usize> = None;
        for anchor in anchors.iter().map(|&(base_index, version_index)| Some((base_index, version_index))).chain(std::iter::once(None)) {
            let base_from = previous_base.map(|index| base_children[index].0 + 1).unwrap_or(0);
            let version_from = previous_version.map(|index| version_children[index].0 + 1).unwrap_or(0);
            let (base_to, version_to) = match anchor {
                Some((base_index, version_index)) => (base_children[base_index].0, version_children[version_index].0),
                None => (base_tokens.len(), version_tokens.len()),
            };
            let source_from = previous_base.map(|index| base_children[index].3).unwrap_or(node_start);
            let source_to = anchor.map(|(base_index, _)| base_children[base_index].2).unwrap_or(node_end);
            // une ancre faite de blancs (des lignes vides, D107) écrit elle-même ses blancs : la suite du gabarit ne les répète pas
            let blank_anchor = anchor.map(|(base_index, _)| base_children[base_index].1).filter(|&node_id| self.source_starts_blank(node_id));
            let (base_region, version_region) = match blank_anchor {
                Some(anchor_node_id) => {
                    // D125 : chaque côté retire les blancs de SON nœud — une ligne vide remplacée par une autre (`lignes: 2` → `1`) n'a
                    // pas le même préfixe que celle de la base
                    let (version_anchor_node_id, anchor_ctx) = match &version_tokens[version_to] {
                        Token::Child(child_node_id, child_ctx) => (*child_node_id, child_ctx.clone()),
                        Token::Text(_) => (anchor_node_id, Ctx::default()),
                    };
                    let base_prefix = self.prefix_of(anchor_node_id, Side::Version, &anchor_ctx)?;
                    let version_prefix = self.prefix_of(version_anchor_node_id, Side::Version, &anchor_ctx)?;
                    (without_trailing(&base_tokens[base_from..base_to], &base_prefix), without_trailing(&version_tokens[version_from..version_to], &version_prefix))
                }
                None => (base_tokens[base_from..base_to].to_vec(), version_tokens[version_from..version_to].to_vec()),
            };
            self.emit_region(&base_region, &version_region, source_from, source_to, &separators, out)?;
            if let Some((base_index, version_index)) = anchor {
                let child_ctx = match &version_tokens[version_children[version_index].0] {
                    Token::Child(_, child_ctx) => child_ctx.clone(),
                    Token::Text(_) => Ctx::default(),
                };
                match self.rewritten_for_context(base_children[base_index].1, &child_ctx, out.recording)? {
                    Some(rewritten) => out.append_trimmed(rewritten), // D126 : l'ancre dans un autre mode (`elif` → `else:` + `if`)
                    None => self.render_node(base_children[base_index].1, &child_ctx, out)?,
                }
                previous_base = Some(base_index);
                previous_version = Some(version_index);
            }
        }
        if saved_reindent.is_some() {
            out.reindent = saved_reindent;
        }
        out.record(version_node_id, start);
        Ok(true)
    }

    /// emit_region — À quoi ça sert (D89 point 4) : le morceau entre deux ancres. Rien n'a changé : le texte source. Des parties
    /// ajoutées au bord d'une ancre (le texte du gabarit de part et d'autre est celui de la base) : le texte source, et la partie neuve
    /// écrite à côté avec son séparateur. Des parties retirées au bord : le texte source du côté gardé. Sinon : le morceau écrit par le
    /// gabarit.
    /// Exemple : entre P1 (`base: str`) et RET (`bool`), base `) -> `, version `, ` P2 `) -> ` : `, strict: bool=False` puis `) -> `
    /// recopié.
    fn emit_region(&self, base_tokens: &[Token], version_tokens: &[Token], source_from: u32, source_to: u32, separators: &[(u32, String, String)], out: &mut Out) -> Result<(), TakalayaError> {
        let split = |tokens: &[Token]| -> (Vec<String>, Vec<(NodeId, Ctx)>) {
            let mut texts = vec![String::new()];
            let mut children = Vec::new();
            for token in tokens {
                match token {
                    Token::Text(text) => texts.last_mut().unwrap().push_str(text),
                    Token::Child(node_id, ctx) => {
                        children.push((*node_id, ctx.clone()));
                        texts.push(String::new());
                    }
                }
            }
            (texts, children)
        };
        let (base_texts, removed) = split(base_tokens);
        let (version_texts, inserted) = split(version_tokens);
        let removed_count = removed.len();
        let inserted_count = inserted.len();
        // D121 : un texte du gabarit écrit à côté d'une partie neuve prend la forme qu'il a dans la source de ce nœud (le séparateur le plus
        // proche de même texte), sinon il reste celui du gabarit
        let separator_form = |text: &str| -> Written {
            if text.is_empty() {
                return Written::Text(String::new());
            }
            separators
                .iter()
                .filter(|(_, gabarit, _)| gabarit == text)
                .min_by_key(|(at, _, _)| at.abs_diff(source_from))
                .map(|(_, _, form)| Written::Text(form.clone()))
                .unwrap_or_else(|| Written::Text(text.to_string()))
        };
        if removed_count == 0 && inserted_count == 0 {
            if base_texts[0] == version_texts[0] {
                return self.copy_with_edits(source_from, source_to, out);
            }
            out.push_template(&version_texts[0]);
            return Ok(());
        }
        if removed_count == 0 {
            if version_texts[inserted_count] == base_texts[0] {
                let forms: Vec<Written> = version_texts[..inserted_count].iter().map(|text| separator_form(text)).collect();
                self.synthesize(&forms, &inserted, false, out)?;
                return self.copy_with_edits(source_from, source_to, out);
            }
            if version_texts[0] == base_texts[0] {
                self.copy_with_edits(source_from, source_to, out)?;
                let forms: Vec<Written> = version_texts[1..].iter().map(|text| separator_form(text)).collect();
                return self.synthesize(&forms, &inserted, true, out);
            }
        }
        if inserted_count == 0 {
            let gap = |index: usize| -> (u32, u32) {
                let from = if index == 0 { source_from } else { self.span_in_file(removed[index - 1].0).map(|(_, end)| end).unwrap_or(source_from) };
                let to = if index == removed_count { source_to } else { self.span_in_file(removed[index].0).map(|(start, _)| start).unwrap_or(source_to) };
                (from, to)
            };
            if version_texts[0] == base_texts[removed_count] {
                let (from, to) = gap(removed_count);
                return self.copy_with_edits(from, to, out);
            }
            // D125 : le bord d'avant une partie retirée faite de blancs n'a pas de texte source (les blancs sont dans la partie, et le
            // texte du gabarit les porte) : il n'est pas recopié — `return 1` / lignes vides / `def b` sans les lignes vides donnerait
            // `return 1def b`
            if version_texts[0] == base_texts[0] && !self.source_starts_blank(removed[0].0) {
                let (from, to) = gap(0);
                return self.copy_with_edits(from, to, out);
            }
        }
        // le morceau réécrit : un texte du gabarit égal à celui de la base au même bord garde le texte source de ce bord (la parenthèse
        // d'un n-uplet, que le gabarit ne trace pas : `[(r(c), n) for …]` dont la première partie change) ; un texte du milieu égal à un
        // texte de la base garde le sien ; sinon la forme des séparateurs (D121)
        // une partie retirée écrite entre parenthèses dans la source (`(c == t).sum`), parenthèses que le gabarit n'écrit pas : elles sont
        // les siennes, pas celles du nœud ; le morceau ne les garde pas (la partie neuve écrit les siennes, D122)
        let bytes = self.source.as_bytes();
        let wrapped = |index: usize| -> bool {
            self.span_in_file(removed[index].0).is_some_and(|(start, end)| {
                start > source_from && (end as usize) < bytes.len() && end < source_to
                    && bytes[start as usize - 1] == b'(' && bytes[end as usize] == b')'
                    && !base_texts[index].ends_with('(') && !base_texts[index + 1].starts_with(')')
            })
        };
        let slot = |index: usize| -> (u32, u32) {
            let mut from = if index == 0 { source_from } else { self.span_in_file(removed[index - 1].0).map(|(_, end)| end).unwrap_or(source_from) };
            let mut to = if index == removed_count { source_to } else { self.span_in_file(removed[index].0).map(|(start, _)| start).unwrap_or(source_to) };
            if index > 0 && wrapped(index - 1) {
                from += 1;
            }
            if index < removed_count && wrapped(index) {
                to -= 1;
            }
            (from, to.max(from))
        };
        // quand rien n'est retiré, le morceau n'a qu'un texte source (le premier bord est aussi le dernier) : il n'est recopié qu'une fois
        let mut source_used = vec![false; removed_count + 1];
        // un bord touché par une partie retirée faite de blancs (des lignes vides, D107) : son texte source est vide, les blancs sont dans
        // la partie ; le texte du gabarit y reste
        for (index, used) in source_used.iter_mut().enumerate() {
            let blank_before = index > 0 && self.source_starts_blank(removed[index - 1].0);
            let blank_after = index < removed_count && self.source_starts_blank(removed[index].0);
            *used = blank_before || blank_after;
        }
        let mut forms: Vec<Written> = Vec::with_capacity(version_texts.len());
        for (index, text) in version_texts.iter().enumerate() {
            let same_slot = if index == 0 {
                Some(0)
            } else if index == inserted_count {
                Some(removed_count)
            } else {
                (1..removed_count).find(|&base_index| base_texts[base_index] == *text)
            };
            if let Some(base_index) = same_slot
                && base_texts[base_index] == *text
                && !source_used[base_index]
            {
                source_used[base_index] = true;
                let (from, to) = slot(base_index);
                forms.push(Written::Source(from, to));
                continue;
            }
            // un bord dont la source porte plus que le gabarit (la parenthèse fermante d'un n-uplet `(a,)` qui reçoit `b`) : ce surplus
            // reste, autour du texte écrit
            let mut form = match separator_form(text) {
                Written::Text(form) => form,
                Written::Source(..) => text.clone(),
            };
            if index == 0 && !source_used[0] {
                let (from, to) = slot(0);
                if let Some(extra) = self.source[from as usize..to as usize].strip_suffix(base_texts[0].as_str())
                    && !extra.is_empty()
                    && only_brackets_or_blanks(extra)
                {
                    source_used[0] = true;
                    form.insert_str(0, extra);
                }
            }
            if index == inserted_count && !source_used[removed_count] {
                let (from, to) = slot(removed_count);
                if let Some(extra) = self.source[from as usize..to as usize].strip_prefix(base_texts[removed_count].as_str())
                    && !extra.is_empty()
                    && only_brackets_or_blanks(extra)
                {
                    source_used[removed_count] = true;
                    form.push_str(extra);
                }
            }
            forms.push(Written::Text(form));
        }
        self.synthesize(&forms, &inserted, false, out)
    }

    /// synthesize — Ce qu'elle fait : écrit les textes du gabarit et les parties neuves en alternance (texte, partie, texte…) ;
    /// `children_first` : la suite commence par une partie. Une partie écrite sans ses blancs de tête (ils sont dans le texte qui la
    /// précède).
    fn synthesize(&self, texts: &[Written], children: &[(NodeId, Ctx)], children_first: bool, out: &mut Out) -> Result<(), TakalayaError> {
        let mut texts = texts.iter();
        if !children_first && let Some(text) = texts.next() {
            self.write_form(text, out);
        }
        for (node_id, ctx) in children {
            let child_out = match self.rewritten_for_context(*node_id, ctx, out.recording)? {
                Some(rewritten) => rewritten,
                None => {
                    let mut child_out = Out::at_column(out.recording, out.column());
                    // D126 : une partie existante rangée à une autre indentation (un `try` sorti d'un `if`) : ses lignes suivent (D122)
                    if !self.rules_only && self.written_from_source(*node_id) && !self.source_starts_blank(*node_id) {
                        child_out.reindent = self.reindent_of(*node_id, &self.prefix_of(*node_id, Side::Version, ctx)?);
                    }
                    self.render_node(*node_id, ctx, &mut child_out)?;
                    child_out
                }
            };
            out.append_trimmed(child_out);
            if let Some(text) = texts.next() {
                self.write_form(text, out);
            }
        }
        Ok(())
    }

    /// write_form — Ce qu'elle fait (D121) : un texte du gabarit, ou le morceau du texte source qui en tient lieu (recopié et noté).
    fn write_form(&self, written: &Written, out: &mut Out) {
        match written {
            Written::Text(text) => out.push_template(text),
            Written::Source(from, to) => out.copy(self.source, *from, *to),
        }
    }

    // ════ les entrées ════

    /// render_file — À quoi ça sert : le texte d'un fichier tel que la version le voit (`render_source`, `fold_into`).
    /// Ce qu'elle fait : le calque du fichier écrit par `render_node` s'il a une étendue, sinon son texte source avec ses éditions.
    pub(crate) fn render_file(&self) -> Result<Out, TakalayaError> {
        let file_node_id = self.file.ok_or(TakalayaError::NoSource(0))?;
        let mut out = Out::new(false);
        self.write_file(file_node_id, &mut out)?;
        Ok(out)
    }

    /// render_file_recorded — Ce qu'elle fait : comme `render_file`, en notant l'endroit de chaque nœud écrit et chaque morceau
    /// recopié (D90).
    pub(crate) fn render_file_recorded(&self) -> Result<Out, TakalayaError> {
        let file_node_id = self.file.ok_or(TakalayaError::NoSource(0))?;
        let mut out = Out::new(true);
        self.write_file(file_node_id, &mut out)?;
        Ok(out)
    }

    fn write_file(&self, file_node_id: NodeId, out: &mut Out) -> Result<(), TakalayaError> {
        match self.span_in_file(file_node_id) {
            Some((0, end)) if end as usize == self.source.len() => self.render_node(file_node_id, &Ctx::default(), out),
            _ => self.copy_with_edits(0, self.source.len() as u32, out),
        }
    }

    /// render_alone — À quoi ça sert : le texte d'un seul nœud (`render_rules`, `render_node`) ; UN saut de ligne de tête retiré : celui
    /// que la règle d'une instruction met devant elle (`\nreturn …`) — les lignes vides d'un nœud `ligne_vide` du début d'un fichier
    /// restent (D107).
    pub(crate) fn render_alone(&self, node_id: NodeId) -> Result<String, TakalayaError> {
        let mut out = Out::new(false);
        let ctx = if self.rules_only { Ctx::default() } else { self.context_of(node_id)? };
        self.render_node(node_id, &ctx, &mut out)?;
        Ok(out.text.strip_prefix('\n').unwrap_or(&out.text).to_string())
    }
}

/// same_but_blanks — Ce qu'elle fait (D121) : vrai si les deux textes ont les mêmes caractères hors blancs, dans le même ordre (`,\n    `
/// est une forme de `, ` ; `, *` n'en est pas une).
fn same_but_blanks(left: &str, right: &str) -> bool {
    left.chars().filter(|character| !character.is_whitespace()).eq(right.chars().filter(|character| !character.is_whitespace()))
}

/// only_brackets_or_blanks — Ce qu'elle fait (D122) : vrai si le texte n'est fait que de blancs, de parenthèses, crochets, accolades.
fn only_brackets_or_blanks(text: &str) -> bool {
    text.chars().all(|character| character.is_whitespace() || "()[]{}".contains(character))
}

/// wrapped_in_parens — Ce qu'elle fait (D122) : vrai si le texte commence par `(` et que cette parenthèse se ferme au dernier caractère.
fn wrapped_in_parens(text: &str) -> bool {
    if !text.starts_with('(') || !text.ends_with(')') {
        return false;
    }
    let mut depth = 0usize;
    for (at, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at == text.len() - 1;
                }
            }
            _ => {}
        }
    }
    false
}

/// fits_limit — Ce qu'elle fait (D131) : la largeur d'une condition faite du seul terme `≤N` (`None` pour `≤`, et vrai pour `≤N+`),
/// sinon rien.
fn fits_limit(condition: &[Vec<Term>]) -> Option<(Option<u32>, bool)> {
    match condition {
        [conjunction] => match conjunction.as_slice() {
            [Term { sibling: Sibling::Own, kind: TermKind::Fits(width, at_least) }] => Some((*width, *at_least)),
            _ => None,
        },
        _ => None,
    }
}

/// fits_from — Ce qu'elle fait (D131) : chaque ligne d'un texte (la première à partir de la colonne `column`) tient dans `limit` colonnes.
fn fits_from(text: &str, column: usize, limit: usize) -> bool {
    text.split('\n').enumerate().all(|(index, line)| (if index == 0 { column } else { 0 }) + line.chars().count() <= limit)
}

/// without_trailing — Ce qu'elle fait : la suite de morceaux sans `suffix` à la fin de son dernier texte (s'il y est).
fn without_trailing(tokens: &[Token], suffix: &str) -> Vec<Token> {
    let mut tokens = tokens.to_vec();
    if let Some(Token::Text(last)) = tokens.last_mut()
        && !suffix.is_empty()
        && last.ends_with(suffix)
    {
        last.truncate(last.len() - suffix.len());
    }
    tokens
}

/// longest_common — Ce qu'elle fait : la plus longue suite commune de deux listes d'ids, en paires d'indices (programmation
/// dynamique ; à égalité, la première occurrence de la base).
fn longest_common(left: &[NodeId], right: &[NodeId]) -> Vec<(usize, usize)> {
    let (rows, columns) = (left.len(), right.len());
    if rows == 0 || columns == 0 {
        return Vec::new();
    }
    let mut table = vec![0u32; (rows + 1) * (columns + 1)];
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            table[row * (columns + 1) + column] = if left[row] == right[column] {
                table[(row + 1) * (columns + 1) + column + 1] + 1
            } else {
                table[(row + 1) * (columns + 1) + column].max(table[row * (columns + 1) + column + 1])
            };
        }
    }
    let mut pairs = Vec::new();
    let (mut row, mut column) = (0, 0);
    while row < rows && column < columns {
        if left[row] == right[column] {
            pairs.push((row, column));
            row += 1;
            column += 1;
        } else if table[(row + 1) * (columns + 1) + column] >= table[row * (columns + 1) + column + 1] {
            row += 1;
        } else {
            column += 1;
        }
    }
    pairs
}

// ═══════════════════════════════ la base lue par le rendu (D133) ═══════════════════════════════

/// Ce que le rendu lit d'une base (D133) : la base chargée (`Takalaya`) et l'archive mappée (`ArchivedView`) écrivent la même ligne d'un
/// fait, le même fichier par les seules règles. Le moteur (`Renderer`) est générique sur ce trait : les mêmes gabarits, lus dans la
/// mémoire ou dans le fichier mappé, sans charger la base.
pub(crate) trait RenderBase {
    /// Les lectures du trait `Read` : `Memory` pour la base chargée, l'archive elle-même pour une archive ; une base de pli (D149 : une
    /// version se rend sur l'une comme sur l'autre).
    type Reader: crate::layer::FoldBase;
    fn reader(&self) -> &Self::Reader;
    /// Le nom affiché d'un nœud (l'étiquette dans la langue des textes, sinon la première).
    fn name(&self, node_id: NodeId) -> Option<&str>;
    /// L'étendue d'un nœud dans le texte de son fichier, et ce texte.
    fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)>;
    fn source(&self, file_node_id: NodeId) -> Option<&str>;
    /// Les sources d'un nœud dans une famille (les composés et calques qui le contiennent), dans l'ordre de la base.
    fn sources_all(&self, node_id: NodeId, family: u8) -> Vec<(NodeId, Count)>;
    /// La notion du gabarit qui vaut pour un type (D87 : la règle `rendu` résolue, D81).
    fn resolved_template(&self, type_node_id: NodeId) -> Option<NodeId>;
    /// L'entrée d'un calque de schéma de ce nom et de cette nature (D76).
    fn schema_entry(&self, container_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Option<NodeId>;
}

/// compile_template — À quoi ça sert (D87, D88) : lire le gabarit d'un type, ses noms cherchés dans le schéma du type : le calque
/// du type, puis ceux qui le contiennent jusqu'au schéma (un rôle propre à un type, D80). La même lecture sur la base et sur l'archive
/// (D133).
/// Exemple : `compile_template(t, renvoi, "\\nreturn[ {valeur}]")` rend le gabarit ; `"{valuer}"` rend « rôle inconnu « valuer » ».
/// Ce qu'elle fait : `parse_template` avec deux recherches par `schema_entry` (nature rôle, nature type) le long de `path`.
pub(crate) fn compile_template<B: RenderBase + ?Sized>(base: &B, type_node_id: NodeId, text: &str) -> Result<Template, String> {
    let containers = path(base.reader(), type_node_id);
    let role_of = |name: &str| containers.iter().find_map(|&container_node_id| base.schema_entry(container_node_id, name, ROLE));
    let type_of_name = |name: &str| containers.iter().find_map(|&container_node_id| base.schema_entry(container_node_id, name, TYPE));
    parse_template(text, &role_of, &type_of_name)
}

/// La base chargée : ses lectures sont celles de la façade ; le gabarit d'un type passe par le cache des règles résolues.
impl RenderBase for Takalaya {
    type Reader = Memory;
    #[inline]
    fn reader(&self) -> &Memory {
        &self.memory
    }
    #[inline]
    fn name(&self, node_id: NodeId) -> Option<&str> {
        Takalaya::name(self, node_id)
    }
    #[inline]
    fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.memory.span(node_id)
    }
    #[inline]
    fn source(&self, file_node_id: NodeId) -> Option<&str> {
        self.memory.source(file_node_id)
    }
    #[inline]
    fn sources_all(&self, node_id: NodeId, family: u8) -> Vec<(NodeId, Count)> {
        self.memory.sources_all(node_id, family)
    }
    #[inline]
    fn resolved_template(&self, type_node_id: NodeId) -> Option<NodeId> {
        self.rule_cache.get(&self.memory, type_node_id).template
    }
    #[inline]
    fn schema_entry(&self, container_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Option<NodeId> {
        Takalaya::schema_entry(self, container_node_id, name, nature_node_id)
    }
}

/// L'archive mappée (D133) : les mêmes lectures, faites dans le fichier ; le gabarit d'un type par `resolve` (l'archive n'a pas de
/// cache : le moteur garde le gabarit lu, une fois par type et par écriture).
impl RenderBase for ArchivedView {
    type Reader = ArchivedView;
    #[inline]
    fn reader(&self) -> &ArchivedView {
        self
    }
    #[inline]
    fn name(&self, node_id: NodeId) -> Option<&str> {
        ArchivedView::name(self, node_id)
    }
    #[inline]
    fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        ArchivedView::span(self, node_id)
    }
    #[inline]
    fn source(&self, file_node_id: NodeId) -> Option<&str> {
        ArchivedView::source(self, file_node_id)
    }
    #[inline]
    fn sources_all(&self, node_id: NodeId, family: u8) -> Vec<(NodeId, Count)> {
        self.memory().sources_all(node_id, family)
    }
    #[inline]
    fn resolved_template(&self, type_node_id: NodeId) -> Option<NodeId> {
        resolve(self, type_node_id).template
    }
    #[inline]
    fn schema_entry(&self, container_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Option<NodeId> {
        ArchivedView::schema_entry(self, container_node_id, name, nature_node_id)
    }
}

impl ArchivedView {
    /// render_rules — À quoi ça sert (D133) : la ligne d'un fait (ou tout nœud) écrite par les SEULES règles de son schéma, lue dans
    /// l'archive sans charger la base : la base à deux calques de Cortex (158 Mo) n'a plus à être chargée pour que takalaya écrive
    /// `@1 [conversation › tour 1 · user] my sister = Paule`.
    /// Exemple : `vue.render_rules(fait)` rend la même chaîne que `t.render_rules(fait, None)` sur la base chargée du même fichier
    /// (T11.66) ; un nœud sans gabarit ni nom rend `NoText`.
    /// Ce qu'elle fait : la règle de `Takalaya::render_rules` sans version : un `Renderer` sans texte source sur l'archive, la largeur
    /// du texte source du fichier du nœud (D131) ; `render_alone`.
    pub fn render_rules(&self, node_id: NodeId) -> Result<String, TakalayaError> {
        let mut renderer = Renderer::without_version(self, None, true)?;
        let file = self.span(node_id).map(|(file_node_id, _, _)| file_node_id).unwrap_or(node_id);
        if let Some(text) = self.source(file) {
            renderer.width = text.lines().map(|line| line.chars().count()).max();
        }
        renderer.render_alone(node_id)
    }

    /// render_node — À quoi ça sert (D133) : le texte d'un nœud tel que l'archive le garde : un nœud qui a une étendue, son texte
    /// source ; un nœud sans étendue, par la règle de son type.
    /// Exemple : `vue.render_node(est_date)` rend la fonction telle qu'écrite dans `dates.py`, comme `t.render_node(est_date, None)`.
    /// Ce qu'elle fait : la règle de `Takalaya::render_node` sans version.
    pub fn render_node(&self, node_id: NodeId) -> Result<String, TakalayaError> {
        let file_node_id = self
            .span(node_id)
            .map(|(file_node_id, _, _)| file_node_id)
            .or_else(|| path(self, node_id).into_iter().find(|&calque_node_id| self.source(calque_node_id).is_some()));
        Renderer::without_version(self, file_node_id, false)?.render_alone(node_id)
    }
}

impl Takalaya {
    /// compile_template — Ce qu'elle fait : `compile_template` (ci-dessus) sur la base chargée : la vérification d'un gabarit à son
    /// écriture (schema.rs).
    pub(crate) fn compile_template(&self, type_node_id: NodeId, text: &str) -> Result<Template, String> {
        compile_template(self, type_node_id, text)
    }

    /// render_rules — À quoi ça sert (D89 point 5) : un nœud écrit par les SEULES règles de son schéma, sans aucun texte source :
    /// ce que les gabarits savent écrire (la mesure de Cortex : les 181 fichiers de poc/ comparés à `ast.unparse`).
    /// Exemple : `render_rules(dates, None)` rend tout `dates.py` réécrit par les gabarits de `schéma:python` (sans commentaires,
    /// guillemets et nombres des littéraux tels qu'écrits) ; `render_rules(paramètre_neuf, Some(v))` rend `strict: bool=False`.
    /// Refus : un nœud sans gabarit ni nom (`NoText`), un gabarit illisible (`Schema(BadTemplate)`).
    /// Ce qu'elle fait : un `Renderer` sans texte source, sur la version si elle est donnée ; `render_alone`. La largeur que lit `{?≤}`
    /// (D131) est celle du texte source du fichier du nœud (le nœud lui-même s'il est un fichier), s'il en a un.
    pub fn render_rules(&self, node_id: NodeId, version_id: Option<VersionId>) -> Result<String, TakalayaError> {
        let mut renderer = Renderer::new(self, None, version_id, true)?;
        let file = self.memory.span(node_id).map(|(file_node_id, _, _)| file_node_id).unwrap_or(node_id);
        if let Some(text) = self.memory.source(file) {
            renderer.width = text.lines().map(|line| line.chars().count()).max();
        }
        renderer.render_alone(node_id)
    }

    /// render_node — À quoi ça sert (D89) : le texte d'un nœud tel qu'une version le voit : un nœud existant, son texte source (ses
    /// descendants modifiés réécrits) ; un nœud neuf, par la règle de son type. Ce que Cortex montre au modèle (« le code de cette
    /// fonction »).
    /// Exemple : dans la version de D89, `render_node(est_date, Some(v))` rend la fonction avec `strict` ; `render_node(p2, Some(v))`
    /// rend `strict: bool=False`.
    /// Ce qu'elle fait : le fichier du nœud (son étendue, ou le premier calque de son chemin qui a un texte source) ; un `Renderer` ;
    /// `render_alone`.
    pub fn render_node(&self, node_id: NodeId, version_id: Option<VersionId>) -> Result<String, TakalayaError> {
        let reader: &dyn Read = &self.memory;
        let file_node_id = self
            .memory
            .span(node_id)
            .map(|(file_node_id, _, _)| file_node_id)
            .or_else(|| path(reader, node_id).into_iter().find(|&calque_node_id| self.memory.source(calque_node_id).is_some()));
        Renderer::new(self, file_node_id, version_id, false)?.render_alone(node_id)
    }
}
