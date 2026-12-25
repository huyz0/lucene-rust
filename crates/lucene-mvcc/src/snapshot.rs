//! Searching the index as of one timestamp.

mod changes;
mod columns;
mod rank;
mod sorted;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use lucene_codecs::buffer_vectors::BufferQuery;
use lucene_codecs::field_infos::FieldInfos;
use lucene_index::index_writer::{DocumentVector, VectorValue};
use lucene_search::field_norms::{avg_field_length, FieldNorms};
use lucene_search::index_searcher::{IndexSearcher, SegmentNorms, StatisticsSource};
use lucene_search::knn_search::{knn_top_hits_by_segment_with, KnnTarget, Probes};
use lucene_search::live_segment::LiveInputs;
use lucene_search::multi_segment::OpenSegment;
use lucene_search::points_query::PointsInput;
use lucene_search::query::{BooleanQuery, Clause};
use lucene_search::similarities::{CollectionStatistics, Similarity, TermStatistics};
use lucene_search::top_docs::TopDocs;
use lucene_search::vector_query::filter_bitsets;
use lucene_search::{ScoreMode, ScoringCollector};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::buffer::{Batch, Buffer};
use crate::chunks::{self, Request, Terms, View};
use crate::document::{check_batch, Change, Document, Schema};
use crate::sealed::keys::KeyRange;
use crate::sealed::{self, Sealed};
use crate::versions::{Mask, Totals};
use crate::{Error, Result, Ts};
pub use columns::ColumnSegment;
pub use rank::Counts;
pub use sorted::SortKey;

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
    /// The keys of the index, when not all.
    range: Option<KeyRange>,
    parts: Vec<Part>,
}

/// Matching documents by number, up to one more than `most`.
struct Few {
    docs: Vec<u32>,
    most: usize,
}

impl Few {
    fn has_more(&self) -> bool {
        self.docs.len() > self.most
    }
}

impl ScoringCollector for Few {
    fn collect(&mut self, doc_id: i32, _score: f32) {
        if !self.has_more() {
            self.docs.extend(u32::try_from(doc_id));
        }
    }

    fn collect_many(&mut self, docs: &[i32], _scores: &[f32], doc_base: i32) -> usize {
        for &doc in docs {
            self.collect(doc_base.saturating_add(doc), 0.0);
        }
        docs.len()
    }

    /// No document scores as much: once there are too many, the rest need
    /// not be found.
    fn min_competitive_score(&self) -> Option<f32> {
        self.has_more().then_some(f32::MAX)
    }

    fn constant_score_hits_needed(&self) -> Option<u64> {
        let left = self.most.saturating_add(1).saturating_sub(self.docs.len());
        u64::try_from(left).ok()
    }

    fn score_mode(&self) -> ScoreMode {
        ScoreMode::TopDocs
    }
}

impl Snapshot {
    pub(crate) fn new(
        ts: Ts,
        schema: Arc<Schema>,
        range: Option<KeyRange>,
        parts: Vec<Part>,
    ) -> Self {
        Snapshot {
            ts,
            schema,
            range,
            parts,
        }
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
    /// original snapshot or adds only what is new. Changes to keys outside
    /// the index's range are left out, as a commit's are.
    ///
    /// # Errors
    /// As [`crate::VersionedIndex::apply`] for a bad batch.
    pub fn with_own_writes(&self, changes: Vec<Change>) -> Result<Snapshot> {
        check_batch(&self.schema, &changes)?;
        let mut own = self.clone();
        let buffer = Buffer::new(Arc::clone(&self.schema))?;
        let mut batch = Batch::default();
        let ours = |c: &Change| self.range.as_ref().is_none_or(|r| r.contains(&c.key));
        for change in changes.into_iter().filter(ours) {
            for part in &mut own.parts {
                part.hide(&change.key)?;
            }
            if let Some(doc) = change.doc {
                batch.push(change.key, doc);
            }
        }
        if !buffer.has_room(&batch) {
            return Err(Error::Full);
        }
        buffer.push(self.ts, batch)?;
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
    /// spans, fuzzy terms, what reads doc values, a range of another shape
    /// than the field's points, and a regexp that does not parse, is longer
    /// than 1,000 bytes or is too large for an automaton.
    pub fn search(&self, query: &BooleanQuery, k: usize) -> Result<Vec<Hit>> {
        self.best(query, k)?
            .score_docs
            .iter()
            .map(|h| self.hit(h.doc, h.score))
            .collect()
    }

    /// The best `n` documents by number.
    fn best(&self, query: &BooleanQuery, n: usize) -> Result<TopDocs> {
        self.searching(query, None, |searcher, exact| {
            Ok(match exact {
                Some(exact) => searcher.search_with_statistics(query, n, exact)?,
                None => searcher.search(query, n)?,
            })
        })
    }

    /// How many documents match `query`.
    ///
    /// # Errors
    /// As [`Self::search`].
    pub fn count(&self, query: &BooleanQuery) -> Result<u64> {
        self.searching(query, None, |searcher, _| Ok(searcher.count(query)?))
    }

    /// Gives `each` the key of every document that `query` matches, in no
    /// order, without scoring any: cheaper than [`Self::search`] where all of
    /// them are wanted. False once there are more than `most`, when it was
    /// given only some. Commits may wait while `each` runs, so it is to be
    /// short, and to ask nothing of the index.
    ///
    /// # Errors
    /// As [`Self::search`].
    pub fn keys(
        &self,
        query: &BooleanQuery,
        most: usize,
        mut each: impl FnMut(&[u8]),
    ) -> Result<bool> {
        let clause = Clause::Boolean(Box::new(query.clone()));
        let request = Request::new(&self.schema, &clause)?;
        let mut left = most;
        for part in self.parts.iter().filter(|p| p.mask.visible > 0) {
            let few = Few {
                docs: Vec::new(),
                most: left,
            };
            let few = collect(&self.schema, part, &part.mask, &clause, &request, few)?;
            if few.has_more() {
                return Ok(false);
            }
            left = left.saturating_sub(few.docs.len());
            part.keys(&few.docs, &mut each)?;
        }
        Ok(true)
    }

    /// Runs `f` over every part that has a visible document, scored on one
    /// scale: with statistics the segments do not hold themselves when a
    /// buffer is among them. A `similarity` scores by them in place of the
    /// default one, looking at every match.
    fn searching<R>(
        &self,
        query: &BooleanQuery,
        similarity: Option<&dyn Similarity>,
        f: impl FnOnce(&IndexSearcher<'_, '_>, Option<&Exact>) -> Result<R>,
    ) -> Result<R> {
        let request = Request::new(&self.schema, &Clause::Boolean(Box::new(query.clone())))?;
        let terms = chunks::terms(&request);
        let live = self.live(&request, &terms)?;
        let live_inputs = live
            .iter()
            .map(|views| {
                let inputs = views.iter().map(|v| v.inputs(self.schema.infos()));
                inputs.collect::<lucene_search::Result<Vec<_>>>()
            })
            .collect::<lucene_search::Result<Vec<_>>>()?;
        let sealed_inputs = self
            .parts
            .iter()
            .map(|p| match &p.source {
                Source::Sealed(s) if p.mask.visible > 0 => {
                    let mut opened = s.reader.open_segments()?;
                    if request.points.is_some() {
                        opened.open_points()?;
                    }
                    Ok(Some(opened))
                }
                _ => Ok(None),
            })
            .collect::<Result<Vec<_>>>()?;
        let fields: Vec<String> = request
            .live
            .fields
            .iter()
            .map(|f| f.field.clone())
            .collect();
        let statistics = self.statistics(&fields)?;
        let average = |field: &str| {
            let t = statistics.get(field)?;
            Some(avg_field_length(t.sum_total_term_freq, t.doc_count))
        };

        let normless: Vec<(String, f32)> = fields
            .iter()
            .filter(|f| {
                let info = self
                    .schema
                    .number(f)
                    .and_then(|n| self.schema.fields().get(n));
                info.is_some_and(|i| i.omit_norms)
            })
            .filter_map(|f| Some((f.clone(), average(f)?)))
            .collect();

        let mut segments: Vec<OpenSegment<'_>> = Vec::with_capacity(self.parts.len());
        let mut norms: Vec<HashMap<String, FieldNorms<'_>>> = Vec::with_capacity(self.parts.len());
        for (i, (part, doc_base)) in self.parts.iter().zip(self.doc_bases()).enumerate() {
            let live_docs = (!part.mask.sees_all()).then_some(&*part.mask.bits);
            for (view, inputs) in live
                .iter()
                .zip(&live_inputs)
                .skip(i)
                .take(1)
                .flat_map(|(views, inputs)| views.iter().zip(inputs))
            {
                segments.push(view.segment(inputs, doc_base));
                let mut own = view.chunk.segment.norms_with_average(&average);
                // As a flushed segment scores a field without norms: each
                // document a length of one, against the real average.
                let max_doc = i32::try_from(view.chunk.len()).unwrap_or(i32::MAX);
                own.extend(normless.iter().map(|(field, average)| {
                    (field.clone(), FieldNorms::unnormed(max_doc, *average))
                }));
                norms.push(own);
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
        let exact = live.iter().any(|v| !v.is_empty()).then(|| Exact {
            hidden: chunks::hidden(&terms, live.iter().flatten()),
            terms,
            totals: statistics,
        });
        let mut searcher = IndexSearcher::new(&segments, &norms)?;
        if let Some(similarity) = similarity {
            searcher.set_similarity(similarity);
            searcher.set_statistics(exact.as_ref().map(|e| e as &dyn StatisticsSource));
        }
        f(&searcher, exact.as_ref())
    }

    /// Each buffer's postings for `request`, none for the other parts.
    fn live(&self, request: &Request, terms: &Terms) -> Result<Vec<Vec<View>>> {
        self.parts
            .iter()
            .map(|p| match &p.source {
                Source::Buffer(b) if p.mask.visible > 0 => {
                    b.chunks.view(b, request, terms, &p.mask)
                }
                _ => Ok(Vec::new()),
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
            // snapshot that large in `Chunk::build` and Lucene's own bound.
            Some(i32::try_from(base).unwrap_or(i32::MAX))
        })
    }

    /// The part document `doc` is in, and its number there.
    fn part_of(&self, doc: i32) -> Option<(&Part, i32)> {
        let mut found = None;
        for (part, base) in self.parts.iter().zip(self.doc_bases()) {
            // Empty parts share their base with the next one: the last part
            // starting at or below `doc` holds it.
            if base <= doc && part.mask.len > 0 {
                found = Some((part, doc.saturating_sub(base)));
            }
        }
        found
    }

    fn hit(&self, doc: i32, score: f32) -> Result<Hit> {
        let found = self.part_of(doc);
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
        let probes = match probes {
            0 => Probes::Auto,
            n => Probes::Fixed(n),
        };
        self.knn_with(field, target, k, candidates, probes, filter)
    }

    /// [`Self::knn`] with more ways to say how many clusters to read:
    /// [`Probes::Growing`] reads until more bring next to nothing nearer.
    ///
    /// # Errors
    /// As [`Self::knn`].
    pub fn knn_with(
        &self,
        field: &str,
        target: &KnnTarget,
        k: usize,
        candidates: usize,
        probes: Probes,
        filter: Option<&Clause>,
    ) -> Result<Vec<Hit>> {
        // Checked as a document's vector is.
        self.schema.check(&Document {
            vectors: vec![DocumentVector {
                field_name: field.to_string(),
                value: match target {
                    KnnTarget::Float(v) => VectorValue::Float32(Arc::new(v.clone())),
                    KnnTarget::Byte(v) => VectorValue::Byte(Arc::new(v.clone())),
                },
            }],
            ..Document::default()
        })?;
        let number = self.schema.number(field).unwrap_or(usize::MAX);
        if k == 0 {
            return Ok(Vec::new());
        }
        let request = filter.map(|c| Request::new(&self.schema, c)).transpose()?;
        let points = request.as_ref().is_some_and(|r| r.points.is_some());
        let mut hits = self.nearest_sealed(field, target, k, candidates, probes, filter, points)?;
        for (part, base) in self.parts.iter().zip(self.doc_bases()) {
            if part.mask.visible == 0 {
                continue;
            }
            match &part.source {
                Source::Sealed(_) => {}
                Source::Buffer(b) => {
                    let Some(graph) = b.graph(number) else {
                        continue;
                    };
                    if graph.is_empty() {
                        continue;
                    }
                    let filtered = match (filter, &request) {
                        (Some(clause), Some(request)) => {
                            Some(matching(&self.schema, part, &part.mask, clause, request)?)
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

    /// The score and the number of the best `k` of each sealed segment, as
    /// [`Self::knn`] looks for them. `points` tells whether `filter` reads
    /// them.
    #[allow(clippy::too_many_arguments)]
    fn nearest_sealed(
        &self,
        field: &str,
        target: &KnnTarget,
        k: usize,
        candidates: usize,
        probes: Probes,
        filter: Option<&Clause>,
        points: bool,
    ) -> Result<Vec<(f32, i32)>> {
        let mut inputs = Vec::with_capacity(self.parts.len());
        for (part, base) in self.parts.iter().zip(self.doc_bases()) {
            if let (Source::Sealed(s), 1..) = (&part.source, part.mask.visible) {
                let mut opened = s.reader.open_segments()?;
                if points {
                    opened.open_points()?;
                }
                let live = (!part.mask.sees_all()).then_some(&*part.mask.bits);
                inputs.push((opened, live, base));
            }
        }
        let mut segments = Vec::with_capacity(inputs.len());
        for (opened, live_docs, doc_base) in &inputs {
            let opened = opened.as_open_segments().into_iter();
            segments.extend(opened.map(|segment| OpenSegment {
                live_docs: *live_docs,
                doc_base: *doc_base,
                ..segment
            }));
        }
        let candidates = candidates.max(k);
        let found =
            knn_top_hits_by_segment_with(&segments, field, target, k, candidates, filter, probes)?;
        Ok(found.iter().map(|h| (h.score, h.doc_id)).collect())
    }
}

/// The documents of `part` that `mask` shows and `clause` matches.
fn matching(
    schema: &Schema,
    part: &Part,
    mask: &Mask,
    clause: &Clause,
    request: &Request,
) -> Result<FixedBitSet> {
    let mut found = FixedBitSet::new(mask.len);
    opened(schema, part, mask, request, |segments| {
        for (seg, mut bits) in segments.iter().zip(filter_bitsets(segments, clause)?) {
            if let Some(live) = seg.live_docs {
                bits.and(live);
            }
            let at = usize::try_from(seg.doc_base).unwrap_or(usize::MAX);
            let len = bits.len().min(mask.len.saturating_sub(at));
            FixedBitSet::or_range(&bits, 0, &mut found, at, len);
        }
        Ok(())
    })?;
    Ok(found)
}

/// `found` with those documents.
fn collect<C: ScoringCollector>(
    schema: &Schema,
    part: &Part,
    mask: &Mask,
    clause: &Clause,
    request: &Request,
    found: C,
) -> Result<C> {
    opened(schema, part, mask, request, |segments| {
        matched(segments, clause, found)
    })
}

/// Runs `f` over the segments of `part`, as far as `mask` shows it, opened
/// for `request`.
fn opened<R>(
    schema: &Schema,
    part: &Part,
    mask: &Mask,
    request: &Request,
    f: impl FnOnce(&[OpenSegment<'_>]) -> Result<R>,
) -> Result<R> {
    match &part.source {
        Source::Buffer(b) => {
            let terms = chunks::terms(request);
            let views = b.chunks.view(b, request, &terms, mask)?;
            let inputs = views
                .iter()
                .map(|v| v.inputs(schema.infos()))
                .collect::<lucene_search::Result<Vec<_>>>()?;
            let segments = views
                .iter()
                .zip(&inputs)
                .map(|(v, inputs)| v.segment(inputs, 0));
            f(&segments.collect::<Vec<_>>())
        }
        Source::Sealed(s) => {
            let mut opened = s.reader.open_segments()?;
            if request.points.is_some() {
                opened.open_points()?;
            }
            let segments = opened.as_open_segments().into_iter();
            let segments = segments.map(|segment| OpenSegment {
                live_docs: Some(&*mask.bits),
                ..segment
            });
            f(&segments.collect::<Vec<_>>())
        }
    }
}

/// `found` with the documents of `segments` that `clause` matches.
fn matched<C: ScoringCollector>(
    segments: &[OpenSegment<'_>],
    clause: &Clause,
    mut found: C,
) -> Result<C> {
    let mut query = BooleanQuery::new();
    query.filter.push(clause.clone());
    let norms = vec![None; segments.len()];
    IndexSearcher::new(segments, &norms)?.search_collector(&query, &mut found)?;
    Ok(found)
}

/// The opened files of a run, which its [`OpenSegment`] borrows.
struct Inputs<'a> {
    postings: LiveInputs<'a>,
    points: Option<PointsInput<'a>>,
}

impl View {
    fn inputs<'a>(&'a self, field_infos: &'a FieldInfos) -> lucene_search::Result<Inputs<'a>> {
        Ok(Inputs {
            postings: self.chunk.segment.inputs()?,
            points: self.chunk.points.as_ref().map(|p| PointsInput {
                reader: p.reader(),
                field_infos,
            }),
        })
    }

    /// Its run as a segment of the search, for a buffer whose documents
    /// start at `doc_base`.
    fn segment<'a>(&'a self, inputs: &'a Inputs<'a>, doc_base: i32) -> OpenSegment<'a> {
        let start = i32::try_from(self.chunk.start).unwrap_or(i32::MAX);
        let base = doc_base.saturating_add(start);
        OpenSegment {
            live_docs: self.live.as_ref(),
            points: inputs.points.as_ref(),
            ..self.chunk.segment.segment(&inputs.postings, base)
        }
    }
}

/// The statistics of exactly the documents a snapshot sees in its buffers,
/// whose runs count every document, and of whole sealed segments.
struct Exact {
    terms: Terms,
    /// By position in `terms`, the documents to leave out.
    hidden: Vec<i64>,
    totals: HashMap<String, Totals>,
}

impl StatisticsSource for Exact {
    fn term_statistics(
        &self,
        field: &str,
        term: &[u8],
        local: TermStatistics,
    ) -> lucene_search::Result<TermStatistics> {
        let at = self
            .terms
            .binary_search_by(|(f, t)| (f.as_str(), t.as_slice()).cmp(&(field, term)));
        let hidden = at.ok().and_then(|at| self.hidden.get(at)).copied();
        Ok(TermStatistics {
            doc_freq: local.doc_freq.saturating_sub(hidden.unwrap_or(0)),
            // BM25 does not read `total_term_freq`.
            ..local
        })
    }

    fn collection_statistics(
        &self,
        field: &str,
        local: Option<CollectionStatistics>,
    ) -> lucene_search::Result<Option<CollectionStatistics>> {
        Ok(self
            .totals
            .get(field)
            .zip(local)
            .map(|(t, local)| CollectionStatistics {
                max_doc: local.max_doc,
                doc_count: t.doc_count,
                sum_total_term_freq: t.sum_total_term_freq,
                sum_doc_freq: t.sum_doc_freq,
            }))
    }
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
            Source::Sealed(s) => {
                let doc = u32::try_from(doc).map_err(sealed::corrupt)?;
                s.key(doc).map(<[u8]>::to_vec)
            }
            Source::Buffer(b) => u32::try_from(doc)
                .ok()
                .and_then(|d| b.key(d))
                .ok_or_else(|| Error::Corrupt("a hit past the buffer".into())),
        }
    }

    fn keys(&self, docs: &[u32], each: &mut dyn FnMut(&[u8])) -> Result<()> {
        match &self.source {
            Source::Sealed(s) => docs.iter().try_for_each(|&doc| {
                each(s.key(doc)?);
                Ok(())
            }),
            Source::Buffer(b) => match b.keys(docs, each) {
                true => Ok(()),
                false => Err(Error::Corrupt("a hit past the buffer".into())),
            },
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
