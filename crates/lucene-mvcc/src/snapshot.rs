//! Searching the index as of one timestamp.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use lucene_codecs::buffer_vectors::BufferQuery;
use lucene_index::concurrent_writer::LiveRequest;
use lucene_index::index_writer::{DocumentVector, VectorValue};
use lucene_search::field_norms::{avg_field_length, FieldNorms};
use lucene_search::index_searcher::{IndexSearcher, SegmentNorms};
use lucene_search::knn_search::{knn_top_hits_with, KnnTarget};
use lucene_search::live_segment::{live_request, LiveSegment};
use lucene_search::multi_segment::OpenSegment;
use lucene_search::query::{BooleanQuery, Clause};
use lucene_search::{ScoreMode, ScoringCollector};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::buffer::Buffer;
use crate::document::{check_batch, Change, Document, Schema};
use crate::sealed::Sealed;
use crate::versions::{Mask, Totals};
use crate::{Error, Result, Ts};

/// A match: the caller's key, and its score.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub key: Vec<u8>,
    pub score: f32,
}

#[derive(Clone)]
pub(crate) enum Source {
    Sealed(Arc<Sealed>),
    Buffer(Arc<Buffer>),
}

/// One part, and what this snapshot sees of it.
#[derive(Clone)]
pub(crate) struct Part {
    pub(crate) source: Source,
    pub(crate) mask: Mask,
}

/// The index as of one timestamp: see [`crate::VersionedIndex::snapshot`].
/// It holds the parts it reads, so seals and commits go on without it.
#[derive(Clone)]
pub struct Snapshot {
    ts: Ts,
    schema: Arc<Schema>,
    parts: Vec<Part>,
}

/// Matching documents as a bit set.
struct Bits(FixedBitSet);

impl ScoringCollector for Bits {
    fn collect(&mut self, doc_id: i32, _score: f32) {
        if let Some(d) = usize::try_from(doc_id).ok().filter(|d| *d < self.0.len()) {
            self.0.set(d);
        }
    }

    fn score_mode(&self) -> ScoreMode {
        ScoreMode::CompleteNoScores
    }
}

impl Snapshot {
    pub(crate) fn new(ts: Ts, schema: Arc<Schema>, parts: Vec<Part>) -> Self {
        Snapshot { ts, schema, parts }
    }

    /// The timestamp it reads at.
    pub fn ts(&self) -> Ts {
        self.ts
    }

    /// How many documents it sees.
    pub fn len(&self) -> usize {
        self.parts
            .iter()
            .map(|p| p.mask.visible)
            .fold(0, usize::saturating_add)
    }

    /// Whether it sees none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// This snapshot with a transaction's own uncommitted changes on top.
    /// They are private to the result: nothing reaches the index, and a
    /// rollback only drops it. `changes` holds each key once, its latest
    /// change; a later statement of the transaction starts again from the
    /// original snapshot or adds only what is new.
    ///
    /// # Errors
    /// As [`crate::VersionedIndex::apply`] for a bad batch.
    pub fn with_own_writes(&self, changes: Vec<Change>) -> Result<Snapshot> {
        check_batch(&self.schema, &changes)?;
        let mut own = self.clone();
        let buffer = Buffer::new(Arc::clone(&self.schema))?;
        if !buffer.has_room(changes.len()) {
            return Err(Error::Full);
        }
        for change in changes {
            for part in &mut own.parts {
                part.hide(&change.key)?;
            }
            if let Some(doc) = change.doc {
                buffer.push(self.ts, change.key, doc)?;
            }
        }
        own.parts.push(Part {
            mask: buffer.versions.visible_at(self.ts),
            source: Source::Buffer(Arc::new(buffer)),
        });
        Ok(own)
    }

    /// The best `k` documents for `query` by BM25, best first; among equal
    /// scores the one indexed first.
    ///
    /// # Errors
    /// [`Error::UnsupportedQuery`] for a clause buffers cannot answer:
    /// points, spans, prefix and other multi-term queries.
    pub fn search(&self, query: &BooleanQuery, k: usize) -> Result<Vec<Hit>> {
        self.searching(query, |searcher| Ok(searcher.search(query, k)?))?
            .score_docs
            .iter()
            .map(|h| self.hit(h.doc, h.score))
            .collect()
    }

    /// How many documents match `query`.
    ///
    /// # Errors
    /// As [`Self::search`].
    pub fn count(&self, query: &BooleanQuery) -> Result<u64> {
        self.searching(query, |searcher| Ok(searcher.count(query)?))
    }

    /// Runs `f` over every part that has a visible document, scored on one
    /// scale.
    fn searching<R>(
        &self,
        query: &BooleanQuery,
        f: impl FnOnce(&IndexSearcher<'_, '_>) -> Result<R>,
    ) -> Result<R> {
        let request = live_request(&Clause::Boolean(Box::new(query.clone())))
            .ok_or(Error::UnsupportedQuery)?;
        let live = self.live(&request)?;
        let live_inputs = live
            .iter()
            .map(|l| l.as_ref().map(LiveSegment::inputs).transpose())
            .collect::<lucene_search::Result<Vec<_>>>()?;
        let sealed_inputs = self
            .parts
            .iter()
            .map(|p| match &p.source {
                Source::Sealed(s) if p.mask.visible > 0 => Ok(Some(s.reader.open_segments()?)),
                _ => Ok(None),
            })
            .collect::<Result<Vec<_>>>()?;
        let fields: Vec<String> = request.fields.iter().map(|f| f.field.clone()).collect();
        let statistics = self.statistics(&fields)?;
        let average = |field: &str| {
            let t = statistics.get(field)?;
            Some(avg_field_length(t.sum_total_term_freq, t.doc_count))
        };

        let mut segments: Vec<OpenSegment<'_>> = Vec::with_capacity(self.parts.len());
        let mut norms: Vec<HashMap<String, FieldNorms<'_>>> = Vec::with_capacity(self.parts.len());
        for (i, (part, doc_base)) in self.parts.iter().zip(self.doc_bases()).enumerate() {
            let live_docs = (!part.mask.sees_all()).then_some(&*part.mask.bits);
            if let (Some(Some(live)), Some(Some(inputs))) = (live.get(i), live_inputs.get(i)) {
                segments.push(OpenSegment {
                    live_docs,
                    ..live.segment(inputs, doc_base)
                });
                norms.push(live.norms_with_average(&average));
            }
            if let (Source::Sealed(s), Some(Some(opened))) = (&part.source, sealed_inputs.get(i)) {
                for segment in opened.as_open_segments() {
                    segments.push(OpenSegment {
                        live_docs,
                        doc_base,
                        ..segment
                    });
                }
                // The other parts' statistics: the reader adds its own.
                let own = part.statistics(&self.schema, &fields)?;
                let others = |field: &str| {
                    let all = statistics.get(field)?;
                    let own = own.get(field).copied().unwrap_or_default();
                    Some((
                        all.sum_total_term_freq
                            .saturating_sub(own.sum_total_term_freq),
                        all.doc_count.saturating_sub(own.doc_count),
                    ))
                };
                norms.extend(s.reader.field_norms_by_field_with(&fields, &others)?.0);
            }
        }
        let norms: Vec<SegmentNorms<'_, '_>> = norms.iter().map(Some).collect();
        f(&IndexSearcher::new(&segments, &norms)?)
    }

    /// Each buffer's visible postings for `request`, `None` for the other
    /// parts.
    fn live(&self, request: &LiveRequest) -> Result<Vec<Option<LiveSegment>>> {
        self.parts
            .iter()
            .map(|p| match &p.source {
                Source::Buffer(b) if p.mask.visible > 0 => b.live(request, &p.mask).map(Some),
                _ => Ok(None),
            })
            .collect()
    }

    /// Each field's collection statistics over the parts searched.
    fn statistics(&self, fields: &[String]) -> Result<HashMap<String, Totals>> {
        let mut all: HashMap<String, Totals> = HashMap::new();
        for part in self.parts.iter().filter(|p| p.mask.visible > 0) {
            for (field, totals) in part.statistics(&self.schema, fields)? {
                all.entry(field).or_default().add(totals);
            }
        }
        Ok(all)
    }

    /// The first global document id of each part.
    fn doc_bases(&self) -> impl Iterator<Item = i32> + '_ {
        self.parts.iter().scan(0usize, |next, p| {
            let base = *next;
            *next = next.saturating_add(p.mask.len);
            // Saturating at the end of the id space: `search` refuses a
            // snapshot that large in `Buffer::live` and Lucene's own bound.
            Some(i32::try_from(base).unwrap_or(i32::MAX))
        })
    }

    fn hit(&self, doc: i32, score: f32) -> Result<Hit> {
        let mut found = None;
        for (part, base) in self.parts.iter().zip(self.doc_bases()) {
            // Empty parts share their base with the next one: the last part
            // starting at or below `doc` holds it.
            if base <= doc && part.mask.len > 0 {
                found = Some((part, doc.saturating_sub(base)));
            }
        }
        let (part, local) = found.ok_or_else(|| Error::Corrupt("a hit in no part".into()))?;
        Ok(Hit {
            key: part.key(local)?,
            score,
        })
    }

    /// The best `k` documents by `field`'s similarity to `target`, among
    /// those `filter` matches when given, best first.
    ///
    /// Buffered vectors are searched through their graph and exactly where
    /// it has not caught up; each sealed segment through its format, looking
    /// at `candidates` (at least `k`) of its best. `probes` is how many
    /// clusters to read of a segment with an IVF index, `0` for the depth it
    /// calibrated; other formats ignore it.
    ///
    /// # Errors
    /// [`Error::InvalidDocument`] for a field that is not a vector field,
    /// a target of another encoding or dimension, and as [`Self::search`]
    /// for `filter`.
    pub fn knn(
        &self,
        field: &str,
        target: &KnnTarget,
        k: usize,
        candidates: usize,
        probes: usize,
        filter: Option<&Clause>,
    ) -> Result<Vec<Hit>> {
        // Checked as a document's vector is.
        self.schema.check(&Document {
            inverted: Vec::new(),
            vectors: vec![DocumentVector {
                field_name: field.to_string(),
                value: match target {
                    KnnTarget::Float(v) => VectorValue::Float32(Arc::new(v.clone())),
                    KnnTarget::Byte(v) => VectorValue::Byte(Arc::new(v.clone())),
                },
            }],
        })?;
        let number = self.schema.number(field).unwrap_or(usize::MAX);
        if k == 0 {
            return Ok(Vec::new());
        }
        let request = filter
            .map(|c| live_request(c).ok_or(Error::UnsupportedQuery))
            .transpose()?;
        let mut hits: Vec<(f32, i32)> = Vec::new();
        for (part, base) in self.parts.iter().zip(self.doc_bases()) {
            if part.mask.visible == 0 {
                continue;
            }
            match &part.source {
                Source::Sealed(s) => {
                    let opened = s.reader.open_segments()?;
                    let live_docs = (!part.mask.sees_all()).then_some(&*part.mask.bits);
                    let segments: Vec<OpenSegment<'_>> = opened
                        .as_open_segments()
                        .into_iter()
                        .map(|segment| OpenSegment {
                            live_docs,
                            ..segment
                        })
                        .collect();
                    let found = knn_top_hits_with(
                        &segments,
                        field,
                        target,
                        k,
                        candidates.max(k),
                        filter,
                        probes,
                    )?;
                    hits.extend(
                        found
                            .iter()
                            .map(|h| (h.score, h.doc_id.saturating_add(base))),
                    );
                }
                Source::Buffer(b) => {
                    let Some(graph) = b.graph(number) else {
                        continue;
                    };
                    if graph.is_empty() {
                        continue;
                    }
                    let filtered = match (filter, &request) {
                        (Some(clause), Some(request)) => {
                            Some(matching(b, &part.mask, clause, request)?)
                        }
                        _ => None,
                    };
                    let accept = filtered.as_ref().unwrap_or(&part.mask.bits);
                    let (count, ordinals) = Buffer::accepted_ordinals(graph, accept, part.mask.len);
                    let query = match target {
                        KnnTarget::Float(v) => BufferQuery::Float32(v.clone()),
                        KnnTarget::Byte(v) => BufferQuery::Byte(v.clone()),
                    };
                    let found = graph.search(
                        &query,
                        k,
                        count,
                        Some(ordinals.as_ref().unwrap_or(accept)),
                    )?;
                    hits.extend(
                        found
                            .iter()
                            .map(|&(doc, score)| (score, doc.saturating_add(base))),
                    );
                }
            }
        }
        hits.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        hits.truncate(k);
        hits.into_iter()
            .map(|(score, doc)| self.hit(doc, score))
            .collect()
    }
}

/// The documents of `buffer` that `mask` shows and `clause` matches.
fn matching(
    buffer: &Buffer,
    mask: &Mask,
    clause: &Clause,
    request: &LiveRequest,
) -> Result<FixedBitSet> {
    let live = buffer.live(request, mask)?;
    let inputs = live.inputs()?;
    let segments = [OpenSegment {
        live_docs: Some(&*mask.bits),
        ..live.segment(&inputs, 0)
    }];
    let mut query = BooleanQuery::new();
    query.filter.push(clause.clone());
    let mut bits = Bits(FixedBitSet::new(mask.len));
    IndexSearcher::new(&segments, &[None])?.search_collector(&query, &mut bits)?;
    Ok(bits.0)
}

impl Part {
    /// Its statistics for `fields`: exactly the visible documents' for a
    /// buffer, the segment's own for a sealed one.
    fn statistics(&self, schema: &Schema, fields: &[String]) -> Result<HashMap<String, Totals>> {
        let mut out = HashMap::new();
        let wanted: HashSet<&String> = fields.iter().collect();
        for field in wanted {
            match &self.source {
                Source::Buffer(_) => {
                    let totals = schema.number(field).and_then(|n| self.mask.totals.get(n));
                    if let Some(totals) = totals {
                        out.insert(field.clone(), *totals);
                    }
                }
                Source::Sealed(s) => {
                    for segment in s.reader.segment_readers() {
                        if let Some((sum, docs)) = segment.field_stats(field)? {
                            out.insert(
                                field.clone(),
                                Totals {
                                    sum_total_term_freq: sum,
                                    doc_count: i64::from(docs),
                                    sum_doc_freq: 0,
                                },
                            );
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    fn key(&self, doc: i32) -> Result<Vec<u8>> {
        match &self.source {
            Source::Sealed(s) => s.key(doc),
            Source::Buffer(b) => u32::try_from(doc)
                .ok()
                .and_then(|d| b.entry(d))
                .map(|e| e.key.clone())
                .ok_or_else(|| Error::Corrupt("a hit past the buffer".into())),
        }
    }

    /// Stops seeing `key`'s version, if it sees one.
    fn hide(&mut self, key: &[u8]) -> Result<()> {
        let at = |doc: u32| usize::try_from(doc).unwrap_or(usize::MAX);
        match &self.source {
            Source::Sealed(s) => {
                for doc in s.find(key)? {
                    self.mask.hide(at(doc), &[]);
                }
            }
            Source::Buffer(b) => {
                if let Some(doc) = b.find(key, |doc| self.mask.sees(at(doc))) {
                    self.mask.hide(at(doc), &b.versions.weights(at(doc)));
                }
            }
        }
        Ok(())
    }
}
