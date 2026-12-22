//! Runs that do not depend on the terms searched for, kept by the fields
//! they hold: the points and the columns of a buffer.

use std::sync::{Arc, Mutex, PoisonError};

use super::{latest, most_bytes};
use crate::Result;

/// What a run takes of the room for those kept.
pub(crate) trait Held {
    fn bytes(&self) -> usize;
}

/// Some fields' runs, by the documents they hold.
struct Entry<T> {
    fields: Vec<i32>,
    runs: Vec<((usize, usize), Arc<T>)>,
}

/// The runs of the last few sets of fields, the latest last.
pub(crate) struct Shared<T>(Mutex<Vec<Entry<T>>>);

impl<T> Default for Shared<T> {
    fn default() -> Self {
        Shared(Mutex::default())
    }
}

impl<T: Held> Shared<T> {
    /// Only whole entries are put in, so a panic elsewhere leaves it usable.
    fn with<R>(&self, f: impl FnOnce(&mut Vec<Entry<T>>) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Where the runs kept of `fields` end.
    pub(super) fn reach(&self, fields: &[i32]) -> usize {
        self.with(|entries| {
            let entry = entries.iter().find(|e| e.fields == fields);
            let ends = entry.iter().flat_map(|e| &e.runs).map(|((_, end), _)| *end);
            ends.max().unwrap_or(0)
        })
    }

    /// How many runs of `fields` are kept.
    #[cfg(test)]
    pub(super) fn runs(&self, fields: &[i32]) -> usize {
        self.with(|entries| {
            let entry = entries.iter().find(|e| e.fields == fields);
            entry.map_or(0, |e| e.runs.len())
        })
    }

    /// Documents `run` of `fields`, made by `make` unless kept. The buffer
    /// has `docs` documents.
    pub(super) fn get(
        &self,
        fields: &[i32],
        run: (usize, usize),
        docs: usize,
        make: impl FnOnce() -> Result<T>,
    ) -> Result<Arc<T>> {
        let kept = self.with(|entries| {
            let at = entries.iter().position(|e| e.fields == fields)?;
            let entry = entries.remove(at);
            let found = entry.runs.iter().find(|(r, _)| *r == run);
            let found = found.map(|(_, made)| Arc::clone(made));
            entries.push(entry);
            found
        });
        if let Some(made) = kept {
            return Ok(made);
        }
        let made = Arc::new(make()?);
        let (start, end) = run;
        self.with(|entries| {
            let at = entries.iter().position(|e| e.fields == fields);
            let mut entry = at.map_or_else(
                || Entry {
                    fields: fields.to_vec(),
                    runs: Vec::new(),
                },
                |at| entries.remove(at),
            );
            // The smaller ones it takes in; another search may have made it
            // too.
            entry.runs.retain(|((s, e), _)| *e <= start || end <= *s);
            entry.runs.push((run, Arc::clone(&made)));
            entries.push(entry);
            let bytes = |e: &Entry<T>| {
                let each = e.runs.iter().map(|(_, made)| made.bytes());
                each.fold(0, usize::saturating_add)
            };
            let keep = latest(entries.iter().map(bytes), most_bytes(docs));
            let drop = entries.len().saturating_sub(keep);
            entries.drain(..drop);
        });
        Ok(made)
    }
}
