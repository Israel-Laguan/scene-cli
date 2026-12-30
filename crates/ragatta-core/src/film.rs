//! The cuts of a scene as one film: their order, their names and what a search finds. Adapted from Il Teatrino.

use crate::diff::ReconcileError;
use crate::model::{CutDef, CutId, Placement, SceneDoc};

/// The one with this id, else the only one with this name.
fn named<'a, T>(key: &str, what: &str, all: impl Iterator<Item = (&'a str, &'a str, &'a T)>) -> Result<Option<&'a T>, ReconcileError> {
    let all: Vec<_> = all.collect();
    let ambiguous = |by: &str| Err(ReconcileError::Invalid(format!("several {what}s have the {by} `{key}`")));
    let mut ids = all.iter().filter(|(id, ..)| *id == key);
    if let Some((.., found)) = ids.next() {
        return if ids.next().is_some() { ambiguous("id") } else { Ok(Some(found)) };
    }
    let mut names = all.iter().filter(|(_, name, _)| *name == key);
    match (names.next(), names.next()) {
        (_, Some(_)) => ambiguous("name"),
        (found, None) => Ok(found.map(|(.., t)| *t)),
    }
}

impl SceneDoc {
    /// A placement by its id, or by a name that only one has. Cuts are played by the id inside, so one that an old file keeps under
    /// another key is refused.
    pub fn placement_named(&self, key: &str) -> Result<&Placement, ReconcileError> {
        let all = self.placements.iter().map(|(id, p)| (id.as_str(), p.name.as_str(), p));
        let found = named(key, "placement", all)?.ok_or_else(|| ReconcileError::UnknownPlacement(key.into()))?;
        match self.placements.get(&found.id) {
            Some(same) if std::ptr::eq(same, found) => Ok(found),
            _ => Err(ReconcileError::Invalid(format!("placement `{key}` has the id `{}` inside; fix the manifest so they match", found.id))),
        }
    }

    /// A cut by its id, or by a name that only one has.
    pub fn cut_named(&self, key: &str) -> Result<&CutDef, ReconcileError> {
        named(key, "cut", self.cuts.iter().map(|c| (c.id.as_str(), c.name.as_str(), c)))?.ok_or_else(|| ReconcileError::UnknownCut(key.into()))
    }

    /// The cuts in the order of the film. A file can have them in another one.
    pub fn film(&self) -> Vec<&CutDef> {
        let mut cuts: Vec<_> = self.cuts.iter().collect();
        cuts.sort_by_key(|c| c.order);
        cuts
    }

    /// The numbers that bring the cuts into this order, only for the cuts that need another one. The numbers in use stay the same
    /// ones, unless two cuts share one.
    pub fn arrange(&self, wanted: &[CutId]) -> Vec<(CutId, u32)> {
        let film = self.film();
        if film.iter().map(|c| &c.id).eq(wanted) {
            return vec![];
        }
        let mut numbers: Vec<u32> = film.iter().map(|c| c.order).collect();
        if numbers.windows(2).any(|w| w[0] == w[1]) {
            numbers = (1..=film.len() as u32).collect();
        }
        let old = |id: &CutId| film.iter().find(|c| c.id == *id).map(|c| c.order);
        wanted.iter().cloned().zip(numbers).filter(|(id, order)| old(id) != Some(*order)).collect()
    }
}

/// Why this cannot be a label.
pub fn check_label(label: &str) -> Result<(), String> {
    let ok = !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b));
    if ok { Ok(()) } else { Err(format!("a label has ASCII letters, digits, _, - and . only, not {label:?}")) }
}

/// What a search for cuts looks for. Nothing matches every cut.
#[derive(Debug, Clone, Default)]
pub struct Search {
    pub label: Option<String>,
    /// In ids, names, notes and labels. Big and small letters are the same.
    pub text: Option<String>,
}

impl Search {
    pub fn finds(&self, cut: &CutDef) -> bool {
        let text = self.text.as_deref().unwrap_or_default().trim().to_lowercase();
        let mut words = [&cut.id, &cut.name, &cut.notes].into_iter().chain(&cut.labels);
        self.label.as_ref().is_none_or(|l| cut.labels.contains(l)) && (text.is_empty() || words.any(|w| w.to_lowercase().contains(&text)))
    }
}
