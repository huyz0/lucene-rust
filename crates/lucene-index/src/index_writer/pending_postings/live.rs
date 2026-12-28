//! Reading the buffered postings for a search, without a flush: one term's
//! documents (and, when asked, its occurrences) decoded from its streams,
//! and the field statistics BM25 needs.

use std::ops::Range;

use lucene_codecs::postings_writer::TermSource;

use super::{span, Columns, Cursor, FieldRuns, PendingPostings, Result};

/// Terms with fewer documents are read from their start each search.
const LIVE_CURSOR_DOCS: u32 = if cfg!(test) { 2 } else { 1024 };

/// How many reads' ends a term keeps at most.
const LIVE_CURSORS: usize = 16;

/// A buffered field's statistics, as a flushed segment would report them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LiveFieldStats {
    pub(crate) num_terms: i64,
    pub(crate) sum_doc_freq: i64,
    pub(crate) sum_total_term_freq: i64,
    pub(crate) doc_count: i32,
    /// Whether some occurrence carried a payload.
    pub(crate) payloads: bool,
}

thread_local! {
    static DECODER: std::cell::RefCell<lucene_codecs::postings::DocBlockDecoder> =
        std::cell::RefCell::default();
}

/// One buffered term's postings, copied out for a search: what a
/// [`lucene_codecs::postings_writer::TermPostings`] holds, with the
/// occurrences of all its documents end to end, so a term of many documents
/// is a few allocations and not one or two for each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveTerm {
    pub term: Vec<u8>,
    /// `(doc, freq)` per document, ascending.
    pub docs: Vec<(i32, i32)>,
    /// Where each document's occurrences end in [`Self::positions`]: one per
    /// document, or none without positions.
    pub ends: Vec<u32>,
    pub positions: Vec<i32>,
    /// Beside [`Self::positions`], or empty for a field without offsets.
    pub offsets: Vec<(i32, i32)>,
    /// The payload bytes of all occurrences, end to end.
    pub payload_bytes: Vec<u8>,
    /// Beside [`Self::positions`], or empty for a field without payloads.
    pub payload_lengths: Vec<u32>,
}

impl LiveTerm {
    pub(super) fn new(term: &[u8], cols: Columns) -> Self {
        LiveTerm {
            term: term.to_vec(),
            docs: cols.docs,
            ends: cols.ends,
            positions: cols.positions,
            offsets: cols.offsets,
            payload_bytes: cols.payload_bytes,
            payload_lengths: cols.payload_lengths,
        }
    }

    /// Drops the documents from `max_doc` on, with their occurrences.
    pub(crate) fn truncate(&mut self, max_doc: i32) {
        let keep = self.docs.partition_point(|&(d, _)| d < max_doc);
        if keep == self.docs.len() {
            return;
        }
        self.docs.truncate(keep);
        self.ends.truncate(keep);
        let occurrences = self.ends.last().map_or(0, |&e| e as usize);
        self.positions.truncate(occurrences);
        self.offsets.truncate(occurrences);
        self.payload_lengths.truncate(occurrences);
        let bytes = self.payload_lengths.iter().map(|&l| l as usize);
        self.payload_bytes
            .truncate(bytes.fold(0, usize::saturating_add));
    }
}

impl TermSource for LiveTerm {
    fn term(&self) -> &[u8] {
        &self.term
    }
    fn docs(&self) -> &[(i32, i32)] {
        &self.docs
    }
    fn position_lists(&self) -> usize {
        self.ends.len()
    }
    fn positions(&self, doc: usize) -> &[i32] {
        self.positions
            .get(span(&self.ends, doc))
            .unwrap_or_default()
    }
    fn offset_lists(&self) -> usize {
        if self.offsets.is_empty() {
            0
        } else {
            self.ends.len()
        }
    }
    fn offsets(&self, doc: usize) -> &[(i32, i32)] {
        self.offsets.get(span(&self.ends, doc)).unwrap_or_default()
    }
    fn payload_bytes(&self) -> &[u8] {
        &self.payload_bytes
    }
    fn payload_lengths(&self) -> &[u32] {
        &self.payload_lengths
    }
}

impl FieldRuns {
    /// The field's statistics over every buffered document.
    pub(crate) fn live_stats(&self) -> LiveFieldStats {
        LiveFieldStats {
            num_terms: i64::try_from(self.terms.count()).unwrap_or(i64::MAX),
            sum_doc_freq: self.sum_doc_freq,
            sum_total_term_freq: self.sum_total_term_freq,
            doc_count: self.doc_count,
            payloads: self.payloads,
        }
    }

    /// The buffered terms `matches` takes, in no order.
    pub(crate) fn live_matching(&self, matches: impl Fn(&[u8]) -> bool) -> Vec<&[u8]> {
        self.live_matching_from(0, matches).0
    }

    /// Those that `matches` takes of the terms added after the first `from`,
    /// in the order they were added, and how many terms there are.
    pub(crate) fn live_matching_from(
        &self,
        from: u32,
        matches: impl Fn(&[u8]) -> bool,
    ) -> (Vec<&[u8]>, u32) {
        let n = u32::try_from(self.terms.count()).unwrap_or(u32::MAX);
        let new = (from..n).map(|id| self.terms.term(id));
        (new.filter(|t| matches(t)).collect(), n)
    }

    /// `term`'s `(doc, freq)` pairs of the documents `from..end`, doc
    /// ascending, onto `out`; nothing when the buffer does not hold the term.
    /// A term of [`LIVE_CURSOR_DOCS`] documents or more is read from where an
    /// earlier read ended before `from`, when one did, and no term much past
    /// `end`.
    pub(crate) fn live_docs_of(
        &self,
        term: &[u8],
        Range { start: from, end }: Range<i32>,
        out: &mut Vec<(i32, i32)>,
    ) {
        let Some(id) = self.terms.find(term) else {
            return;
        };
        let run = &self.runs[id as usize];
        let blocks = self.sealed_blocks(id);
        if let Some(last) = blocks.last() {
            // The sealed blocks from the first reaching `from`, then the
            // documents written after them, then the newest. A block that
            // does not decode leaves the term to its stream.
            let at = out.len();
            let first = blocks.partition_point(|b| b.last_doc < from);
            // The first block to reach `end` is the last with any before it.
            let reached = blocks.partition_point(|b| b.last_doc < end);
            let decoded = DECODER.with(|d| {
                let mut d = d.borrow_mut();
                blocks
                    .iter()
                    .enumerate()
                    .take(reached.saturating_add(1))
                    .skip(first)
                    .try_for_each(|(i, b)| {
                        let prev = i
                            .checked_sub(1)
                            .and_then(|p| blocks.get(p))
                            .map_or(-1, |p| p.last_doc);
                        d.decode(&b.bytes, prev, self.freqs, from, out)
                    })
            });
            if decoded.is_ok() {
                if reached < blocks.len() {
                    let keep = out[at..].partition_point(|d| d.0 < end);
                    out.truncate(at.saturating_add(keep));
                    return;
                }
                let mut r = self.pool.resume(last.end, run.docs);
                let mut doc = last.last_doc;
                while !r.eof() {
                    let freq = r.next_doc(&mut doc);
                    if doc >= end {
                        return;
                    }
                    if doc >= from {
                        out.push((doc, if self.freqs { freq } else { 1 }));
                    }
                }
                if (from..end).contains(&run.last_doc) {
                    out.push((run.last_doc, if self.freqs { run.freq } else { 1 }));
                }
                return;
            }
            debug_assert!(false, "a sealed block decodes");
            out.truncate(at);
        }
        let [docs_start, _] = self.starts[id as usize];
        let cursored = run.doc_count >= LIVE_CURSOR_DOCS;
        let lock = || {
            self.live_cursors
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        let start = (cursored && from > 0)
            .then(|| {
                lock().get(&id).and_then(|cs| {
                    cs.iter()
                        .filter(|c| c.doc < from)
                        .max_by_key(|c| c.doc)
                        .copied()
                })
            })
            .flatten();
        let mut r = match start {
            Some(c) => self.pool.resume(c.docs, run.docs),
            None => self.pool.reader(docs_start, run.docs),
        };
        // The document the next code is a delta from: every document
        // before where the read starts is at most it.
        let mut doc = start.map_or(0, |c| c.doc);
        // Where the read stood after the last document it wanted.
        let mut stop = None;
        while !r.eof() {
            let before = (r.pos(), doc);
            let freq = r.next_doc(&mut doc);
            if doc >= end {
                stop = Some(before);
                break;
            }
            if doc >= from {
                out.push((doc, if self.freqs { freq } else { 1 }));
            }
        }
        if cursored {
            let (docs, doc) = stop.unwrap_or_else(|| (r.pos(), doc));
            let end = Cursor {
                docs,
                prox: None,
                doc,
            };
            let mut cursors = lock();
            let cs = cursors.entry(id).or_default();
            if !cs.iter().any(|c| c.doc == doc) {
                if cs.len() >= LIVE_CURSORS {
                    cs.remove(0);
                }
                cs.push(end);
            }
        }
        if stop.is_none() && run.doc_count > 0 && (from..end).contains(&run.last_doc) {
            out.push((run.last_doc, if self.freqs { run.freq } else { 1 }));
        }
    }

    /// `term`'s postings of the documents before `docs.end` as a flush would
    /// write them, documents in buffered order; its occurrences only when
    /// `positions` is set and the field indexes them, and without them only
    /// the documents in `docs`. `None` when the buffer does not hold the term.
    pub(crate) fn live_term(
        &self,
        term: &[u8],
        positions: bool,
        docs: Range<i32>,
    ) -> Result<Option<LiveTerm>> {
        let Some(id) = self.terms.find(term) else {
            return Ok(None);
        };
        let mut cols = Columns::default();
        if positions && self.positions {
            let end = docs.end;
            self.decode(id, &mut cols)?;
            let mut whole = LiveTerm::new(term, cols);
            whole.truncate(end);
            return Ok(Some(whole));
        }
        self.live_docs_of(term, docs, &mut cols.docs);
        Ok(Some(LiveTerm::new(term, cols)))
    }
}

impl PendingPostings {
    /// Field `number`'s buffered postings, if any document gave it a term.
    pub(crate) fn live_field(&self, number: i32) -> Option<&FieldRuns> {
        self.fields.get(&number)
    }

    /// Every field's [`FieldRuns::live_stats`], by field number.
    pub(crate) fn live_stats_all(&self) -> std::collections::HashMap<i32, LiveFieldStats> {
        self.fields
            .iter()
            .map(|(&n, f)| (n, f.live_stats()))
            .collect()
    }
}

#[cfg(test)]
mod tests;
