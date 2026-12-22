//! The live writer's in-memory storage on its own, for a caller that keeps
//! row versions: it says which documents a reader sees, and when they are
//! written to a segment.
//!
//! Nothing here deletes, flushes or takes a lock. A document is appended
//! once and stays; the caller holds the buffer behind its own lock, keeps
//! which documents are visible beside it, and drops the buffer whole once
//! a segment has them.

use std::ops::Range;

use lucene_codecs::points::PackedPointsField;
use lucene_codecs::postings_writer::TermSource;

use super::*;
use crate::concurrent_writer::HARD_MAX_BYTES_PER_SLOT;
use crate::index_writer::pending_postings::{Checkpoints, TermView};
use crate::index_writer::{explicit_error, ExplicitDocument, IndexWriter, InvertedTerms};

/// Documents appended in order, their terms readable at once: see the
/// module documentation.
pub struct VersionBuffer {
    cfg: Arc<IndexingConfig>,
    postings: PendingPostings,
    columns: LiveColumns,
    explicit: PackedFields,
    /// Where reads with positions go on from.
    checkpoints: Checkpoints,
    /// An append stopped part way: the last document may be incomplete.
    broken: bool,
    /// The most bytes of postings, which address their streams with 32 bits:
    /// [`HARD_MAX_BYTES_PER_SLOT`].
    limit: usize,
}

impl VersionBuffer {
    /// An empty buffer for the fields registered in `writer`
    /// ([`IndexWriter::register_field`]). It keeps that schema: fields
    /// registered later are not in it, and `writer` never sees its
    /// documents.
    ///
    /// # Errors
    /// When explicit documents are not enabled, or the index is sorted.
    pub fn new(writer: &IndexWriter<'_>) -> Result<Self> {
        let cfg = writer.shared_config();
        if cfg.sorts_documents() {
            return Err(explicit_error("a version buffer keeps no index sort"));
        }
        // Refused unless explicit documents are enabled.
        cfg.explicit_add_options(&[])?;
        Ok(Self::with_config(cfg))
    }

    /// Another empty buffer for the same fields.
    #[must_use]
    pub fn new_empty(&self) -> Self {
        Self::with_config(Arc::clone(&self.cfg))
    }

    fn with_config(cfg: Arc<IndexingConfig>) -> Self {
        let mut postings = PendingPostings::default();
        postings.seal_blocks();
        let mut columns = LiveColumns::default();
        // Documents are read back from `explicit`: no second copy of their
        // doc values and points.
        columns.chunk.give_up();
        columns.doc_values.refuse();
        VersionBuffer {
            cfg,
            postings,
            columns,
            explicit: PackedFields::default(),
            checkpoints: Checkpoints::default(),
            broken: false,
            limit: HARD_MAX_BYTES_PER_SLOT,
        }
    }

    /// Appends `docs` and returns their numbers. Every document is checked
    /// before any is added.
    ///
    /// # Errors
    /// For a document the schema refuses or one with stored fields, which
    /// are not kept, and for a buffer that is full. The buffer is as before.
    pub fn append(&mut self, docs: Vec<ExplicitDocument>) -> Result<Range<i32>> {
        if self.broken {
            return Err(Error::LiveSearch("an earlier append failed".into()));
        }
        let options = self.cfg.explicit_add_options(&docs)?;
        if docs.iter().any(|d| !d.stored.is_empty()) {
            return Err(explicit_error("a version buffer keeps no stored fields"));
        }
        let start = self.len();
        let end = i32::try_from(docs.len())
            .ok()
            .and_then(|n| start.checked_add(n))
            .ok_or_else(|| explicit_error("too many buffered documents"))?;
        if !self.has_room(&docs) {
            return Err(explicit_error("the version buffer is full"));
        }
        self.broken = true;
        for ((doc, options), number) in docs.into_iter().zip(options).zip(start..) {
            let mut fields = doc.fields;
            for (inv, options) in fields.inverted.iter_mut().zip(options) {
                if let Some(options) = options {
                    self.postings.add_field(number, inv, options)?;
                    // The postings hold them now.
                    std::mem::take(&mut inv.terms).recycle();
                }
            }
            self.columns.record(number, &fields, None, &self.cfg);
            self.explicit.push(fields);
        }
        self.broken = false;
        Ok(start..end)
    }

    /// Whether the postings of `docs` fit, however they are laid out:
    /// [`Self::append`] refuses them otherwise.
    pub fn has_room(&self, docs: &[ExplicitDocument]) -> bool {
        docs.iter()
            .map(|d| d.fields.ram_bytes())
            .fold(self.postings.bytes(), usize::saturating_add)
            <= self.limit
    }

    /// How many documents it holds.
    pub fn len(&self) -> i32 {
        i32::try_from(self.explicit.len()).unwrap_or(i32::MAX)
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.explicit.len() == 0
    }

    /// The postings and norms of documents `docs` for `request`, in the
    /// buffer's numbering ([`LiveBufferField::norms_from`] is `docs.start`),
    /// as [`ConcurrentIndexWriter::live_view_snapshot_from`] gives them, but
    /// a term with positions too has only its documents in `docs`. No
    /// document is reported deleted, and the field statistics count every
    /// document appended so far: the caller knows which it shows.
    ///
    /// A term's documents before `docs` are not decoded again, but for a few
    /// hundred.
    ///
    /// # Errors
    /// For postings that do not decode.
    pub fn read(&self, docs: Range<i32>, request: &LiveRequest) -> Result<LiveBuffer> {
        let max_doc = docs.end.min(self.len());
        let view = ViewBuffer {
            id: 0,
            max_doc,
            deleted: Vec::new(),
            in_slot: false,
            chunks: false,
            stats: self.postings.live_stats_all(),
            bounds: HashMap::new(),
            vector_graphs: Vec::new(),
            vector_lists: Vec::new(),
        };
        let mut wanted: Vec<Wanted<'_>> = request
            .fields
            .iter()
            .filter_map(|r| {
                let info = self.cfg.field_by_name(&r.field)?;
                let mut terms: Vec<&[u8]> = r.terms.iter().map(Vec::as_slice).collect();
                terms.sort_unstable();
                terms.dedup();
                Some(Wanted {
                    info,
                    terms,
                    patterns: &r.patterns,
                    positions: r.positions && info.index_options.subsumes_positions(),
                })
            })
            .collect();
        let source = Source {
            postings: &self.postings,
            columns: &self.columns,
            explicit: &self.explicit,
            vectors: &[],
            num_docs: self.explicit.len(),
        };
        let start = docs.start.max(0);
        // Terms with positions are read here, not from their first document.
        let mut occurrences: Vec<Option<Vec<&[u8]>>> = Vec::new();
        for w in &mut wanted {
            if self.postings.live_field(w.info.number).is_none() {
                continue; // not in the result
            }
            let here = w.positions && w.patterns.is_empty();
            occurrences.push(here.then(|| std::mem::take(&mut w.terms)));
        }
        let mut read = read_buffer(&source, &view, &wanted, start)?;
        for (field, terms) in read.fields.iter_mut().zip(occurrences) {
            let number = field.info.number;
            if let Some((terms, runs)) = terms.zip(self.postings.live_field(number)) {
                let from = (&self.checkpoints, number);
                field.terms = terms
                    .iter()
                    .filter_map(|t| runs.live_term_range(t, (start, max_doc), from))
                    .collect();
            }
        }
        Ok(read)
    }

    /// Documents `docs` as they were appended, each field's terms in no
    /// particular order, to be written to a segment. A range that starts
    /// where the last one ended goes on from there; another reads the
    /// longer terms from their start.
    ///
    /// # Errors
    /// For buffered data that does not decode.
    pub fn documents(&self, docs: Range<i32>) -> Result<Vec<ExplicitDocument>> {
        let (base, end) = (docs.start.max(0), docs.end.min(self.len()));
        let (from, to) = (
            usize::try_from(base).unwrap_or(0),
            usize::try_from(end).unwrap_or(0),
        );
        let mut out: Vec<ExplicitDocument> = Vec::with_capacity(to.saturating_sub(from));
        if from >= to {
            return Ok(out);
        }
        self.explicit.for_each_range(from, to, |_, fields| {
            out.push(ExplicitDocument {
                stored: Vec::new(),
                fields: std::mem::take(fields),
            });
            Ok(())
        })?;
        let mut numbers: Vec<i32> = out
            .iter()
            .flat_map(|d| d.fields.inverted.iter().map(|i| i.field_number))
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        for number in numbers {
            // Room for an average document at once: grown a term at a time,
            // the lists cost more than the decoding.
            let stats = self.postings.live_field(number).map(|f| f.live_stats());
            let average = |sum: i64| {
                let docs = i64::from(stats.map_or(0, |s| s.doc_count));
                let each = sum.checked_div(docs).unwrap_or(0);
                usize::try_from(each).unwrap_or(0).saturating_add(4)
            };
            let terms = average(stats.map_or(0, |s| s.sum_doc_freq));
            let occurrences = average(stats.map_or(0, |s| s.sum_total_term_freq));
            let mut lists: Vec<InvertedTerms> = out
                .iter()
                .map(|d| {
                    let has = d.fields.inverted.iter().any(|i| i.field_number == number);
                    if has {
                        InvertedTerms::with_capacity(terms, terms.saturating_mul(8), occurrences)
                    } else {
                        InvertedTerms::default()
                    }
                })
                .collect();
            self.postings
                .stream_field_below(number, None, Some((base, end)), &mut |terms| {
                    terms.iter().for_each(|t| scatter(t, &mut lists));
                    Ok(())
                })?;
            for (doc, terms) in out.iter_mut().zip(lists) {
                let inverted = &mut doc.fields.inverted;
                if let Some(inv) = inverted.iter_mut().find(|i| i.field_number == number) {
                    inv.terms = terms;
                }
            }
        }
        Ok(out)
    }

    /// The terms of `field` that any of `patterns` matches, in no order, but
    /// for the first `seen` the field got; and how many it has now. Terms
    /// are only ever added, so a caller that keeps both asks for the rest.
    ///
    /// For [`Self::read`] of a term's documents from the first asked for on,
    /// which with positions a [`LiveFieldRequest::patterns`] does not give.
    pub fn matching(
        &self,
        field: &str,
        patterns: &[LivePattern],
        seen: u32,
    ) -> (Vec<Vec<u8>>, u32) {
        let info = self.cfg.field_by_name(field);
        let Some(runs) = info.and_then(|i| self.postings.live_field(i.number)) else {
            return (Vec::new(), seen);
        };
        let matches = |t: &[u8]| patterns.iter().any(|p| p.matches(t));
        let (terms, now) = runs.live_matching_from(seen, matches);
        (terms.into_iter().map(<[u8]>::to_vec).collect(), now)
    }

    /// The points of documents `docs` in each of the points fields `fields`,
    /// the documents numbered from `docs.start`: what
    /// [`lucene_codecs::points::write_packed`] takes, but for the fields none
    /// of them has, which are empty.
    ///
    /// # Errors
    /// For buffered data that does not decode.
    pub fn points(&self, docs: Range<i32>, fields: &[i32]) -> Result<Vec<PackedPointsField>> {
        let mut out: Vec<PackedPointsField> = fields
            .iter()
            .filter_map(|&n| self.cfg.field_by_number(n))
            .filter(|f| f.point_dimension_count > 0)
            .map(|f| PackedPointsField {
                field_number: f.number,
                num_dims: f.point_dimension_count,
                num_index_dims: f.point_index_dimension_count,
                bytes_per_dim: f.point_num_bytes,
                ..PackedPointsField::default()
            })
            .collect();
        let from = usize::try_from(docs.start.max(0)).unwrap_or(0);
        let to = usize::try_from(docs.end.min(self.len())).unwrap_or(0);
        if from >= to {
            return Ok(out);
        }
        self.explicit.for_each_range(from, to, |doc, fields| {
            let doc = i32::try_from(doc).unwrap_or(i32::MAX);
            for p in &fields.points {
                let field = out.iter_mut().find(|f| f.field_number == p.field_number);
                // `append` refused a point that is not packed bytes.
                if let (Some(field), FieldValue::Binary(value)) = (field, &p.value) {
                    field.docs.push(doc);
                    field.values.extend_from_slice(value);
                }
            }
            Ok(())
        })?;
        Ok(out)
    }

    /// The heap it holds.
    pub fn ram_bytes(&self) -> usize {
        self.postings
            .bytes()
            .saturating_add(self.columns.ram_bytes())
            .saturating_add(self.columns.chunk_ram_bytes())
            .saturating_add(self.explicit.ram_bytes())
            .saturating_add(self.checkpoints.ram_bytes())
    }
}

/// Adds `term` to the list of each document that has it, numbered as `lists`.
fn scatter(term: &TermView<'_>, lists: &mut [InvertedTerms]) {
    let mut payloads: Vec<&[u8]> = Vec::new();
    let (mut lengths, mut bytes) = (term.payload_lengths().iter(), term.payload_bytes());
    for (i, &(doc, freq)) in term.docs().iter().enumerate() {
        let positions = term.positions(i);
        payloads.clear();
        // One length per occurrence, or none in a field without payloads.
        for &l in lengths.by_ref().take(positions.len()) {
            let (payload, rest) = bytes.split_at_checked(l as usize).unwrap_or((bytes, &[]));
            payloads.push(payload);
            bytes = rest;
        }
        let list = usize::try_from(doc).ok().and_then(|d| lists.get_mut(d));
        if let Some(list) = list {
            list.push(term.term(), freq, positions, term.offsets(i), &payloads);
        }
    }
}

impl std::fmt::Debug for VersionBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VersionBuffer")
            .field("len", &self.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
