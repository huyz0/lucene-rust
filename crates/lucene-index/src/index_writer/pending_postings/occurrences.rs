//! Reading a range of a buffered term's documents with their occurrences.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use lucene_codecs::postings_writer::TermPostings;

use super::{Columns, Cursor, FieldRuns, Occurrence};

/// A term's streams are entered at most this many of its documents before
/// those a read wants.
const APART: usize = if cfg!(test) { 3 } else { 256 };

/// Where terms' streams stood at every [`APART`]th document, by field number
/// and term id and ascending, as far as reads have gone: a term's streams only grow, so a
/// later read goes on from there whatever it asks for.
#[derive(Debug, Default)]
pub(crate) struct Checkpoints(Mutex<HashMap<(i32, u32), Vec<Cursor>>>);

impl Checkpoints {
    /// Only whole cursors are put in, so a panic elsewhere leaves it usable.
    fn lock(&self) -> MutexGuard<'_, HashMap<(i32, u32), Vec<Cursor>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn ram_bytes(&self) -> usize {
        self.lock()
            .values()
            .map(|c| c.capacity().saturating_mul(std::mem::size_of::<Cursor>()))
            .fold(0, usize::saturating_add)
    }
}

impl FieldRuns {
    /// `term`'s documents `start..end` as a flush would write them, with
    /// their occurrences, which the field (`number`) indexes; `None` when it
    /// has none there. Its streams are read from the last of `checkpoints`
    /// before `start`; those passed on the way are added.
    pub(crate) fn live_term_range(
        &self,
        term: &[u8],
        (start, end): (i32, i32),
        (checkpoints, number): (&Checkpoints, i32),
    ) -> Option<TermPostings> {
        let id = self.terms.find(term)?;
        let run = self.runs.get(id as usize)?;
        let &[docs_start, prox_start] = self.starts.get(id as usize)?;
        let (from, known) = match checkpoints.lock().get(&(number, id)) {
            Some(all) => {
                let before = all.partition_point(|c| c.doc < start);
                let from = before.checked_sub(1).and_then(|i| all.get(i)).copied();
                (from, all.last().map_or(-1, |c| c.doc))
            }
            None => (None, -1),
        };
        let (mut docs, mut prox) = match from.and_then(|c| Some((c.docs, c.prox?))) {
            Some((d, p)) => (self.pool.resume(d, run.docs), self.pool.resume(p, run.prox)),
            None => (
                self.pool.reader(docs_start, run.docs),
                self.pool.reader(prox_start, run.prox),
            ),
        };
        let mut doc = from.map_or(0, |c| c.doc);
        let mut cols = Columns::default();
        let mut passed: Vec<Cursor> = Vec::new();
        let mut since = 0usize;
        loop {
            if since >= APART {
                since = 0;
                if doc > known {
                    passed.push(Cursor {
                        docs: docs.pos(),
                        prox: Some(prox.pos()),
                        doc,
                    });
                }
            }
            if docs.eof() {
                // The newest document is not in the stream yet.
                if run.doc_count > 0 && (start..end).contains(&run.last_doc) {
                    self.take_doc(run.last_doc, run.freq, Some(&mut prox), 0, &mut cols);
                }
                break;
            }
            let freq = docs.next_doc(&mut doc);
            if doc >= end {
                break;
            }
            if doc >= start {
                self.take_doc(doc, freq, Some(&mut prox), 0, &mut cols);
            } else {
                let mut last = Occurrence::default();
                for _ in 0..freq {
                    self.read_occurrence(&mut prox, &mut last, None);
                }
            }
            since = since.saturating_add(1);
        }
        if !passed.is_empty() {
            let mut all = checkpoints.lock();
            let all = all.entry((number, id)).or_default();
            // Another read may have gone further meanwhile.
            let known = all.last().map_or(-1, |c| c.doc);
            all.extend(passed.into_iter().filter(|c| c.doc > known));
        }
        (!cols.docs.is_empty()).then(|| self.postings_of(term, cols))
    }

    /// `cols`, one term's, as the postings writer takes them.
    fn postings_of(&self, term: &[u8], cols: Columns) -> TermPostings {
        let ranges = || {
            let starts = std::iter::once(0).chain(cols.ends.iter().copied());
            starts.zip(&cols.ends).map(|(a, &b)| a as usize..b as usize)
        };
        let mut out = TermPostings {
            term: term.to_vec(),
            positions: ranges()
                .map(|r| cols.positions.get(r).unwrap_or_default().to_vec())
                .collect(),
            ..TermPostings::default()
        };
        if self.offsets {
            out.offsets = ranges()
                .map(|r| cols.offsets.get(r).unwrap_or_default().to_vec())
                .collect();
        }
        out.docs = cols.docs;
        out.payload_bytes = cols.payload_bytes;
        out.payload_lengths = cols.payload_lengths;
        out
    }
}
