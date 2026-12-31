//! KNN searches over a reader's segments, in the shapes OpenSearch's k-NN
//! plugin runs them.
//!
//! - [`KnnLeafQuery`] searches each segment on its own: its top `k` documents
//!   (the `faiss` engine's `KNNQuery`, which returns `k` hits per segment), or
//!   every document whose score reaches a threshold (a radial search). It is a
//!   [`DocumentQuery`], so it sits in a query tree like any leaf, and its
//!   filter is its [`crate::extended_query::DocumentClause`]'s.
//! - [`knn_top_hits`] is `AbstractKnnVectorQuery.rewrite`: the top `k` of the
//!   whole reader (the `lucene` engine's `KnnFloatVectorQuery`), which a
//!   caller turns into a [`crate::extended_query::DocAndScoreQuery`].
//!
//! A segment's vectors are found through its reader
//! ([`SegmentReader::knn_vectors_for`]): the flat vectors and, when the
//! field has one, its HNSW graph or IVF index. A field with neither is
//! searched exhaustively, as Java does.

use lucene_codecs::buffer_vectors::{BufferQuery, BufferSearch};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::collector::{ScoreDoc, ScoringCollector};
use crate::directory_reader::SegmentReader;
use crate::document::DocumentQuery;
use crate::join::BitSetProducer;
use crate::multi_segment::OpenSegment;
use crate::query::Clause;
use crate::vector_query::{
    self, ByteVectorSimilarityQuery, FloatVectorSimilarityQuery, GraphReader, KnnByteVectorQuery,
    KnnFloatVectorQuery, KnnSegment, VectorsInput,
};
use crate::{Error, Result};

mod by_segment;
pub use by_segment::{knn_top_hits_by_segment, knn_top_hits_by_segment_with};
pub use lucene_ivf::Probes;

/// The greediness the k-NN plugin gives Lucene's radial search (`0.95`; the Lucene
/// default is `0.9`): how far below the threshold the graph walk keeps going.
pub const RADIAL_GREEDINESS: f32 = 0.95;

/// A KNN query vector: `float[]` or Java's signed `byte[]` verbatim.
#[derive(Debug, Clone, PartialEq)]
pub enum KnnTarget {
    Float(Vec<f32>),
    Byte(Vec<u8>),
}

/// What a [`KnnLeafQuery`] keeps of each segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KnnLeafKind {
    /// The segment's `k` best documents, the graph walked with a beam of
    /// `max(k, ef_search)`.
    TopK { k: usize, ef_search: usize },
    /// Every document scoring at least `min_score`
    /// (`FloatVectorSimilarityQuery`'s `resultSimilarity`).
    Radial { min_score: f32 },
}

/// A KNN search run segment by segment: see the module doc.
#[derive(Debug, Clone, PartialEq)]
pub struct KnnLeafQuery {
    pub field: String,
    pub target: KnnTarget,
    pub kind: KnnLeafKind,
    /// The most hits a radial search of one segment may return over an IVF or
    /// disk HNSW index before it fails; see [`DEFAULT_RADIAL_CAP`].
    pub radial_cap: usize,
    /// The `efSearch` a Faiss HNSW index is walked with, the k-NN plugin's
    /// `method_parameters.ef_search`; `None` leaves it to the index
    /// ([`KnnFloatVectorQuery::native_ef_search`]), at least the plugin's
    /// default of 100 for a radial search. Float targets only.
    pub native_ef_search: Option<usize>,
}

/// The hits a radial search of one IVF or disk HNSW segment may return before
/// it fails. Those indexes have no walk that stops at a threshold, so a radial
/// search grows a top-k search until a hit falls under the threshold; this
/// bounds that growth (and the hits kept) instead of letting a loose threshold
/// read the whole segment.
pub const DEFAULT_RADIAL_CAP: usize = 100_000;

/// The `k` a native radial search starts from, and the factor it grows by.
const RADIAL_START: usize = 64;
const RADIAL_GROWTH: usize = 4;
/// The least beam of a native radial search's graph walk (the plugin's `ef_search` default).
const RADIAL_MIN_BEAM: usize = 100;

impl KnnLeafQuery {
    /// The query, checked as Java's constructors check it: `k >= 1`, a
    /// threshold that is a number, a float target that is finite.
    pub fn new(field: impl Into<String>, target: KnnTarget, kind: KnnLeafKind) -> Result<Self> {
        match kind {
            KnnLeafKind::TopK { k: 0, .. } => {
                return Err(Error::InvalidKnnQuery("k must be at least 1".into()))
            }
            KnnLeafKind::Radial { min_score } if min_score.is_nan() => {
                return Err(Error::InvalidKnnQuery(format!(
                    "resultSimilarity must have a valid value; got {min_score}"
                )))
            }
            _ => {}
        }
        if let KnnTarget::Float(v) = &target {
            vector_query::check_finite(v)?;
        }
        Ok(Self {
            field: field.into(),
            target,
            kind,
            radial_cap: DEFAULT_RADIAL_CAP,
            native_ef_search: None,
        })
    }

    /// See [`Self::native_ef_search`].
    pub fn with_native_ef_search(mut self, ef_search: Option<usize>) -> Self {
        self.native_ef_search = ef_search;
        self
    }

    /// This query failing, as a radial search over an IVF or disk HNSW index,
    /// past `cap` hits in one segment (at least 1).
    pub fn with_radial_cap(mut self, cap: usize) -> Self {
        self.radial_cap = cap.max(1);
        self
    }

    /// A radial search over a native index: top-k searches of growing `k`
    /// (and, over IVF, growing probes) until one returns a hit under
    /// `min_score`, so the work follows the hits returned and not the
    /// documents of the segment.
    fn native_radial(
        &self,
        input: &VectorsInput<'_>,
        target: &[f32],
        min_score: f32,
        max_doc: i32,
        field_number: i32,
    ) -> Result<Vec<ScoreDoc>> {
        let docs = usize::try_from(max_doc).unwrap_or(0).max(1);
        // The probes the index would use for this field, and how many clusters
        // it has; 0 for an index without clusters.
        let (base_probes, clusters) = match &input.hnsw {
            Some(GraphReader::Ivf(ivf)) => ivf
                .field(field_number)
                .map_or((0, 0), |f| (f.auto_nprobe(), f.clusters())),
            _ => (0, 0),
        };
        let mut k = RADIAL_START.min(docs);
        let mut probes = base_probes;
        // The hits of the round before: a graph walk can miss documents a
        // wider one finds, so growth stops only once a round finds nothing
        // new, not at the first result under the threshold.
        let mut previous = 0;
        loop {
            let mut q = KnnFloatVectorQuery::new(self.field.clone(), target.to_vec(), k)?
                .with_ef_search(k.max(RADIAL_MIN_BEAM).min(docs));
            if probes > 0 {
                q = q.with_ivf_nprobes(probes);
            }
            let mut hits = vector_query::search_knn_float_vector_query(input, &q)?;
            let found = hits.len();
            hits.retain(|h| h.score >= min_score);
            if hits.len() > self.radial_cap {
                return Err(Error::InvalidKnnQuery(format!(
                    "radial search matched more than {} documents in one segment",
                    self.radial_cap
                )));
            }
            let reaches_all = k >= docs && (clusters == 0 || probes >= clusters);
            if reaches_all || (hits.len() < found && hits.len() <= previous) {
                return Ok(hits);
            }
            previous = hits.len();
            k = k.saturating_mul(RADIAL_GROWTH).min(docs);
            if probes > 0 {
                probes = probes.saturating_mul(RADIAL_GROWTH).min(clusters);
            }
        }
    }

    /// This segment's hits, local doc ids, in no particular order.
    fn leaf_hits(
        &self,
        reader: &SegmentReader,
        live_docs: Option<&FixedBitSet>,
        filter: Option<&FixedBitSet>,
    ) -> Result<Vec<ScoreDoc>> {
        let Some(owned) = open_leaf(reader, &self.field)? else {
            return Ok(Vec::new());
        };
        let input = owned.input(reader, live_docs, filter);
        let field_number = reader
            .field_infos()
            .fields
            .iter()
            .find(|f| f.name == self.field)
            .map_or(-1, |f| f.number);
        // A beam wider than the segment finds what one of its size does; the
        // bound keeps a request's `k` or `ef_search` from sizing the heaps.
        let kind = match self.kind {
            KnnLeafKind::TopK { k, ef_search } => {
                let docs = usize::try_from(reader.max_doc).unwrap_or(0).max(1);
                KnnLeafKind::TopK {
                    k: k.min(docs),
                    ef_search: ef_search.min(docs),
                }
            }
            radial => radial,
        };
        match (kind, &self.target) {
            (KnnLeafKind::TopK { k, ef_search }, KnnTarget::Float(t)) => {
                let q = KnnFloatVectorQuery::new(self.field.clone(), t.clone(), k)?
                    .with_ef_search(ef_search)
                    .with_native_ef_search(self.native_ef_search);
                vector_query::search_knn_float_vector_query(&input, &q)
            }
            (KnnLeafKind::TopK { k, ef_search }, KnnTarget::Byte(t)) => {
                let q = KnnByteVectorQuery::new(self.field.clone(), t.clone(), k)?
                    .with_ef_search(ef_search);
                vector_query::search_knn_byte_vector_query(&input, &q)
            }
            (KnnLeafKind::Radial { min_score }, KnnTarget::Float(t))
                if matches!(
                    input.hnsw,
                    Some(GraphReader::Ivf(_) | GraphReader::HnswDisk { .. })
                ) =>
            {
                self.native_radial(&input, t, min_score, reader.max_doc, field_number)
            }
            (KnnLeafKind::Radial { min_score }, KnnTarget::Float(t)) => {
                if let (Some(GraphReader::Faiss(faiss)), None) = (&input.hnsw, input.filter) {
                    if let Some(hits) = faiss_radial(
                        faiss,
                        &input,
                        field_number,
                        t,
                        min_score,
                        self.native_ef_search,
                    )? {
                        return Ok(hits);
                    }
                }
                let q = FloatVectorSimilarityQuery::new(
                    self.field.clone(),
                    t.clone(),
                    min_score,
                    RADIAL_GREEDINESS,
                )?;
                let seg = [KnnSegment {
                    vectors: input,
                    doc_base: 0,
                }];
                vector_query::float_vector_similarity_hits(&seg, &q)
            }
            (KnnLeafKind::Radial { min_score }, KnnTarget::Byte(t)) => {
                let q = ByteVectorSimilarityQuery::new(
                    self.field.clone(),
                    t.clone(),
                    min_score,
                    RADIAL_GREEDINESS,
                )?;
                let seg = [KnnSegment {
                    vectors: input,
                    doc_base: 0,
                }];
                vector_query::byte_vector_similarity_hits(&seg, &q)
            }
        }
    }
}

/// A radial search of a Faiss HNSW index as the stock plugin runs it: Faiss's
/// range search, one walk of the query's `ef_search` (else the index's
/// recorded `efSearch`, at least the plugin's default) that returns the
/// matches it reaches. Deleted documents are walked but not returned.
/// `None` for an index kind the range search does not cover.
fn faiss_radial(
    faiss: &lucene_index::faiss_vectors::FaissReader,
    input: &VectorsInput<'_>,
    field_number: i32,
    target: &[f32],
    min_score: f32,
    named: Option<usize>,
) -> Result<Option<Vec<ScoreDoc>>> {
    let Some(field) = faiss.field(field_number) else {
        return Ok(None);
    };
    // The plugin walks the query's `ef_search`, else the `efSearch` the index
    // recorded. Lucene-rust's own stock-layout files record faiss's 16, so
    // the walk is kept at the plugin's default of 100 at least.
    let recorded = if faiss.is_stock() {
        field
            .index()
            .recorded_ef_search()
            .and_then(|ef| usize::try_from(ef).ok())
            .unwrap_or(0)
    } else {
        0
    };
    let beam = named.unwrap_or(recorded.max(RADIAL_MIN_BEAM)).max(1);
    let params = lucene_faiss::SearchParams {
        ef_search: Some(beam),
        nprobe: None,
    };
    let live = input.live_docs.map(|l| move |doc: i32| l.get_doc(doc));
    let found = field.range_search(
        target,
        min_score,
        &params,
        live.as_ref().map(|f| f as &dyn Fn(i32) -> bool),
    )?;
    Ok(found.map(|hits| {
        hits.into_iter()
            .map(|(doc_id, score)| ScoreDoc { doc_id, score })
            .collect()
    }))
}

impl DocumentQuery for KnnLeafQuery {
    fn field(&self) -> Option<&str> {
        Some(&self.field)
    }

    fn score_leaf(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        self.score_leaf_filtered(leaf, boost, None, collector)
    }

    fn score_leaf_filtered(
        &self,
        leaf: &OpenSegment<'_>,
        boost: f32,
        filter: Option<&FixedBitSet>,
        collector: &mut dyn ScoringCollector,
    ) -> Result<()> {
        let Some(reader) = leaf.reader else {
            return Err(Error::MissingSegmentReader(format!(
                "KNN query on {:?}",
                self.field
            )));
        };
        let mut hits = self.leaf_hits(reader, leaf.live_docs, filter)?;
        hits.sort_unstable_by_key(|h| h.doc_id);
        for h in hits {
            collector.collect(h.doc_id, h.score * boost);
        }
        Ok(())
    }

    fn constant_score(&self) -> bool {
        false
    }

    fn needs_live_docs(&self) -> bool {
        true
    }

    fn empty_filter_matches_nothing(&self) -> bool {
        true
    }

    fn equals(&self, other: &dyn DocumentQuery) -> bool {
        other
            .as_any_query()
            .downcast_ref::<Self>()
            .is_some_and(|o| o == self)
    }
}

/// One segment's opened vector readers for a field.
struct LeafVectors<'r> {
    flat: lucene_codecs::vectors::FlatVectorsReader<'r>,
    graph: Option<lucene_codecs::hnsw_vectors::HnswVectorsReader<'r>>,
    ivf: Option<std::sync::Arc<lucene_ivf::IvfReader>>,
    scalar_quantized:
        Option<lucene_codecs::scalar_quantized_vectors::ScalarQuantizedVectorsReader<'r>>,
    hnsw_codes: Option<std::sync::Arc<lucene_index::hnsw_quant_vectors::HnswCodesReader>>,
    disk_hnsw: Option<std::sync::Arc<lucene_disk_hnsw::DiskHnswReader>>,
    faiss: Option<std::sync::Arc<lucene_index::faiss_vectors::FaissReader>>,
}

impl<'r> LeafVectors<'r> {
    fn input<'a>(
        &'a self,
        reader: &'a SegmentReader,
        live_docs: Option<&'a FixedBitSet>,
        filter: Option<&'a FixedBitSet>,
    ) -> VectorsInput<'a>
    where
        'r: 'a,
    {
        VectorsInput {
            flat: self.flat.clone(),
            hnsw: match (
                &self.ivf,
                &self.scalar_quantized,
                &self.hnsw_codes,
                &self.disk_hnsw,
            ) {
                _ if self.faiss.is_some() => self.faiss.clone().map(GraphReader::Faiss),
                (Some(ivf), _, _, _) => Some(GraphReader::Ivf(ivf.clone())),
                (None, Some(codes), _, _) => Some(GraphReader::ScalarQuantized {
                    graph: self.graph.clone(),
                    codes: codes.clone(),
                }),
                (None, None, Some(codes), _) => Some(GraphReader::HnswQuantized {
                    graph: self.graph.clone(),
                    codes: codes.clone(),
                }),
                (None, None, None, Some(disk)) => Some(GraphReader::HnswDisk {
                    graph: self.graph.clone(),
                    disk: disk.clone(),
                }),
                (None, None, None, None) => self.graph.clone().map(GraphReader::from),
            },
            field_infos: reader.field_infos(),
            live_docs,
            filter,
            max_doc: reader.max_doc,
        }
    }
}

/// Use the segment codec when possible. A remapped reader exposes vectors
/// in a different document space and must score its own ordinals.
pub(crate) fn nearest_in_leaf<R: crate::reader::LeafReader + ?Sized>(
    leaf: &R,
    field: &str,
    target: KnnTarget,
    k: usize,
    accept: Option<&FixedBitSet>,
    limit: u64,
) -> Result<(Vec<ScoreDoc>, bool)> {
    use lucene_codecs::field_infos::VectorEncoding;
    let max = leaf.max_doc() as usize;
    if k == 0 || max == 0 {
        return Ok((Vec::new(), false));
    }
    if accept.is_some_and(|bits| bits.len() != max) {
        return Err(Error::IllegalArgument(
            "acceptDocs must span the leaf".into(),
        ));
    }
    let Some(info) = leaf
        .field_infos()
        .field_by_name(field)
        .filter(|f| f.vector_dimension > 0)
    else {
        return Ok((Vec::new(), false));
    };
    let (encoding, dim) = match &target {
        KnnTarget::Float(v) => (VectorEncoding::Float32, v.len()),
        KnnTarget::Byte(v) => (VectorEncoding::Byte, v.len()),
    };
    if info.vector_encoding != encoding {
        return Ok((Vec::new(), false));
    }
    if info.vector_dimension as usize != dim {
        return Err(Error::IllegalArgument(format!(
            "vector dimension mismatch for {field}"
        )));
    }
    if let Some(reader) = leaf.segment_reader() {
        if let Some(owned) = open_leaf(reader, field)? {
            // Only the in-memory HNSW traversal honors a visit budget.
            // For bounded calls on other readers, scan their raw values.
            let budgeted = owned.graph.is_some()
                && owned.ivf.is_none()
                && owned.disk_hnsw.is_none()
                && owned.faiss.is_none();
            if budgeted || limit == u64::MAX {
                let input = owned.input(reader, accept, None);
                return vector_query::direct::nearest(&input, field, target, k, limit);
            }
        }
    }
    let mut hits = crate::collector::TopDocsCollector::new(k.min(max));
    let accepted = |doc: i32| {
        let i = doc as usize;
        i < max && accept.is_none_or(|bits| bits.get(i))
    };
    let mut visited = 0u64;
    let sim = info.vector_similarity_function;
    match target {
        KnnTarget::Float(v) => {
            if let Some(values) = leaf.float_vector_values(field)? {
                for ord in 0..values.size() {
                    let doc = values.ord_to_doc(ord)?;
                    if accepted(doc) {
                        if visited >= limit {
                            break;
                        }
                        visited += 1;
                        hits.collect(doc, sim.score(&v, &values.vector_value(ord)?));
                    }
                }
            }
        }
        KnnTarget::Byte(v) => {
            if let Some(values) = leaf.byte_vector_values(field)? {
                for ord in 0..values.size() {
                    let doc = values.ord_to_doc(ord)?;
                    if accepted(doc) {
                        if visited >= limit {
                            break;
                        }
                        visited += 1;
                        hits.collect(doc, sim.score_bytes(&v, &values.vector_value(ord)?));
                    }
                }
            }
        }
    }
    Ok((hits.top_docs().to_vec(), visited >= limit))
}

/// `field`'s vector readers in `reader`, `None` when the segment has no
/// vectors for it.
fn open_leaf<'r>(reader: &'r SegmentReader, field: &str) -> Result<Option<LeafVectors<'r>>> {
    let Some(info) = reader
        .field_infos()
        .fields
        .iter()
        .find(|f| f.name == field && f.vector_dimension > 0)
    else {
        return Ok(None);
    };
    let Some((flat, graph)) = reader.knn_vectors_for(info.number)? else {
        return Ok(None);
    };
    let ivf = reader.ivf_for(info.number)?;
    let scalar_quantized = reader.scalar_quantized_for(info.number)?;
    let hnsw_codes = reader.hnsw_codes_for(info.number)?;
    let disk_hnsw = reader.disk_hnsw_for(info.number)?;
    let faiss = reader.faiss_for(info.number)?;
    Ok(Some(LeafVectors {
        flat,
        graph,
        ivf,
        scalar_quantized,
        hnsw_codes,
        disk_hnsw,
        faiss,
    }))
}

/// `KnnFloatVectorQuery(field, target, candidates, filter)` rewritten over
/// `segments`, then cut to its best `k` (OpenSearch's `OSKnnFloatVectorQuery`,
/// which searches `max(k, ef_search)` candidates and keeps `k`): global doc
/// ids, best first. Every segment must carry its reader; its `live_docs` are
/// the deletions the search skips.
///
/// # Errors
/// A `k` or `candidates` below `1`, a target whose dimension or encoding is
/// not the field's, unreadable vector files.
pub fn knn_top_hits(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
) -> Result<Vec<ScoreDoc>> {
    top_hits(
        segments,
        field,
        target,
        k,
        candidates,
        filter,
        None,
        0,
        &[],
        Depth::AS_ASKED,
    )
}

/// [`knn_top_hits`] probing `ivf_nprobes` clusters in each segment whose
/// field has an IVF index (`IvfVectorsFormat`); `0` probes the
/// depth each segment calibrated. Other formats ignore it.
///
/// # Errors
/// As [`knn_top_hits`].
pub fn knn_top_hits_with(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    ivf_nprobes: usize,
) -> Result<Vec<ScoreDoc>> {
    top_hits(
        segments,
        field,
        target,
        k,
        candidates,
        filter,
        None,
        ivf_nprobes,
        &[],
        Depth::AS_ASKED,
    )
}

/// The documents of an indexing buffer, read as consecutive segments of a
/// reader, whose vectors of a field have an index kept over them as they
/// arrived ([`BufferSearch`]: an HNSW graph or IVF cluster lists).
#[derive(Debug, Clone)]
pub struct BufferedVectors<'a> {
    pub index: &'a dyn BufferSearch,
    /// How many of the graph's vectors the reader holds.
    pub count: i32,
    /// The segments holding the buffer's documents, in order from its first
    /// document: each segment's documents are the next `max_doc` of the
    /// buffer.
    pub segments: std::ops::Range<usize>,
}

/// [`knn_top_hits_with`] where each of `buffers` is searched through its
/// index (the vectors it has not reached yet exactly) instead of scanning
/// its segments one by one. The hits merge as every segment's do: the
/// scores are the flat format's either way.
///
/// `exploration_slack` is the graph walks' opt-in adaptive beam stop over
/// the best `k` ([`KnnFloatVectorQuery::exploration_slack`]); the buffers'
/// own indexes do not take it.
///
/// # Errors
/// As [`knn_top_hits`], a `buffers` segment outside `segments`, and a
/// slack that is not a finite number `>= 0`.
#[allow(clippy::too_many_arguments)]
pub fn knn_top_hits_buffered(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    ivf_nprobes: usize,
    buffers: &[BufferedVectors<'_>],
    exploration_slack: Option<f32>,
) -> Result<Vec<ScoreDoc>> {
    top_hits(
        segments,
        field,
        target,
        k,
        candidates,
        filter,
        None,
        ivf_nprobes,
        buffers,
        Depth {
            exploration_slack,
            ..Depth::AS_ASKED
        },
    )
}

/// [`knn_top_hits`] over a nested field (the `lucene` engine's
/// `OSDiversifyingChildrenFloatKnnVectorQuery`): the best child of each of
/// the best `k` parents, the blocks `parents` closes.
///
/// With `expand` (`expand_nested_docs`, k-NN's `ExpandNestedDocsQuery`)
/// every child of those parents that passes the filter and has a vector is
/// scored too, and all of them are returned, best first.
///
/// # Errors
/// As [`knn_top_hits`], and the parent filter's own errors.
#[allow(clippy::too_many_arguments)]
pub fn knn_top_hits_nested(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    parents: &dyn BitSetProducer,
    expand: bool,
) -> Result<Vec<ScoreDoc>> {
    knn_top_hits_nested_with(
        segments, field, target, k, candidates, filter, parents, expand, 0,
    )
}

/// [`knn_top_hits_nested`] probing `ivf_nprobes` clusters in each segment
/// whose field has an IVF index (`0`: the depth each segment calibrated),
/// more when fewer than `k` parents are in reach. Other formats ignore it.
///
/// # Errors
/// As [`knn_top_hits_nested`].
#[allow(clippy::too_many_arguments)]
pub fn knn_top_hits_nested_with(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    parents: &dyn BitSetProducer,
    expand: bool,
    ivf_nprobes: usize,
) -> Result<Vec<ScoreDoc>> {
    top_hits(
        segments,
        field,
        target,
        k,
        candidates,
        filter,
        Some((parents, expand)),
        ivf_nprobes,
        &[],
        Depth::AS_ASKED,
    )
}

/// What [`knn_top_hits_options`] searches with beyond the query itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct KnnSearchOptions {
    /// The clusters an IVF field probes in each segment; `0` probes the
    /// depth each segment calibrated.
    pub ivf_nprobes: usize,
    /// [`KnnFloatVectorQuery::native_ef_search`].
    pub native_ef_search: Option<usize>,
}

impl KnnSearchOptions {
    /// See [`Self::ivf_nprobes`].
    pub fn with_ivf_nprobes(mut self, nprobes: usize) -> Self {
        self.ivf_nprobes = nprobes;
        self
    }

    /// See [`Self::native_ef_search`].
    pub fn with_native_ef_search(mut self, ef_search: Option<usize>) -> Self {
        self.native_ef_search = ef_search;
        self
    }
}

/// [`knn_top_hits_with`], or [`knn_top_hits_nested_with`] when `nested`
/// names the parents and whether to expand them, with `options`.
///
/// # Errors
/// As [`knn_top_hits_nested`].
#[allow(clippy::too_many_arguments)]
pub fn knn_top_hits_options(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    nested: Option<(&dyn BitSetProducer, bool)>,
    options: KnnSearchOptions,
) -> Result<Vec<ScoreDoc>> {
    top_hits(
        segments,
        field,
        target,
        k,
        candidates,
        filter,
        nested,
        options.ivf_nprobes,
        &[],
        Depth {
            native_ef_search: options.native_ef_search,
            ..Depth::AS_ASKED
        },
    )
}

/// What a grouped KNN search ([`knn_top_hits_grouped`]) groups by: a
/// single-valued keyword or numeric doc-values field, read as field
/// collapsing reads it (documents without a value form one group), and the
/// documents kept of each group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnnGroupBy {
    pub field: String,
    pub kind: crate::top_field::CollapseKind,
    /// At least one.
    pub per_group: usize,
}

/// A hit of the merge across segments: ordered by score, then the lower
/// global document first.
#[derive(Debug, Clone, Copy)]
struct MergedHit(ScoreDoc);

impl PartialEq for MergedHit {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for MergedHit {}
impl PartialOrd for MergedHit {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for MergedHit {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0
            .score
            .total_cmp(&o.0.score)
            .then_with(|| o.0.doc_id.cmp(&self.0.doc_id))
    }
}
impl lucene_util::group_top::GroupItem for MergedHit {
    fn doc(&self) -> i32 {
        self.0.doc_id
    }
}

/// [`knn_top_hits_with`] grouped (an extension, as Milvus' `group_by_field`
/// with `group_size`): the best `group_by.per_group` documents of each of
/// the best `k` groups of `group_by`'s field, global doc ids, best first.
/// Each segment's walk collects by group, keeping `candidates` groups, so
/// a group whose documents all score alike cannot crowd the others out of
/// the beam; the segments' groups are merged by their values. Keeping
/// several documents a group, the walks look for each group's best alone,
/// and every document of the best `k` groups is then scored in every
/// segment. A realtime buffer's documents are searched through their
/// segments' own vectors, not the buffer's graph, as a nested search does.
///
/// # Errors
/// As [`knn_top_hits`], and the group field's: doc values of a type
/// `group_by.kind` does not read, or several values on one document.
#[allow(clippy::too_many_arguments)]
pub fn knn_top_hits_grouped(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    group_by: &KnnGroupBy,
    ivf_nprobes: usize,
) -> Result<Vec<ScoreDoc>> {
    use crate::top_field::{CollapseValue, GroupColumn};
    use lucene_util::group_top::GroupTop;
    use std::collections::HashMap;
    use vector_query::{GroupFill, GroupMembers};
    let filters = match filter {
        Some(f) => Some(vector_query::filter_bitsets(segments, f)?),
        None => None,
    };
    let mut opened = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    let mut columns = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    for seg in segments {
        let Some(reader) = seg.reader else {
            return Err(Error::MissingSegmentReader(format!(
                "KNN query on {field:?}"
            )));
        };
        let vectors = open_leaf(reader, field)?;
        columns.push(match vectors {
            Some(_) => Some(GroupColumn::open(
                reader,
                seg,
                &group_by.field,
                group_by.kind,
            )?),
            None => None,
        });
        opened.push((reader, vectors));
    }
    let docs = opened
        .iter()
        .map(|(reader, _)| usize::try_from(reader.max_doc).unwrap_or(0))
        .fold(0usize, usize::saturating_add)
        .max(1);
    let per_group = group_by.per_group.max(1);
    let candidates = candidates.max(k).min(docs);
    let mut knn = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    let mut leaves = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    for (i, (seg, (reader, vectors))) in segments.iter().zip(&opened).enumerate() {
        let Some(vectors) = vectors else { continue };
        let filter = filters.as_ref().map(|f| &f[i]);
        knn.push(KnnSegment {
            vectors: vectors.input(reader, seg.live_docs, filter),
            doc_base: seg.doc_base,
        });
        leaves.push(i);
    }
    if knn.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Box<dyn Fn(i32) -> i32 + '_>> = leaves
        .iter()
        .map(|&i| -> Box<dyn Fn(i32) -> i32 + '_> {
            match &columns[i] {
                Some(c) => Box::new(move |doc| c.doc_group(doc)),
                None => Box::new(|_| -1),
            }
        })
        .collect();
    let docs_total = docs;
    // Each leaf's groups as `per_group` and `fill` set them, searched, and
    // the segments' hits merged by their groups' values: best first, so a
    // group dropped by the merge has nothing left that could bring it back.
    let mut values: Vec<CollapseValue> = Vec::new();
    let run = |per_group: usize,
               fills: Option<&[(GroupMembers<'_>, Vec<i32>)]>,
               values: &mut Vec<CollapseValue>|
     -> Result<GroupTop<MergedHit>> {
        let groups: Vec<Option<vector_query::SegmentGroups<'_>>> = leaves
            .iter()
            .enumerate()
            .map(|(at, &i)| {
                Some(vector_query::SegmentGroups {
                    group: &*ids[at],
                    groups: columns[i].as_ref().map_or(1, GroupColumn::groups).max(1),
                    per_group,
                    fill: fills.map(|f| GroupFill {
                        members: f[at].0,
                        groups: &f[at].1,
                    }),
                })
            })
            .collect();
        let per_segment = match target {
            KnnTarget::Float(t) => {
                let q = KnnFloatVectorQuery::new(field, t.clone(), candidates)?
                    .with_ivf_nprobes(ivf_nprobes);
                vector_query::grouped::explore_grouped_float_knn_per_segment(&knn, &groups, &q)?
            }
            KnnTarget::Byte(t) => {
                let q = KnnByteVectorQuery::new(field, t.clone(), candidates)?;
                vector_query::grouped::explore_grouped_byte_knn_per_segment(&knn, &groups, &q)?
            }
        };
        let mut numbered: HashMap<CollapseValue, i32> = HashMap::new();
        values.clear();
        let mut all: Vec<(i32, MergedHit)> = Vec::new();
        for ((&i, seg), hits) in leaves.iter().zip(&knn).zip(per_segment) {
            let Some(column) = columns[i].as_ref() else {
                continue;
            };
            for h in hits {
                let value = column.value_of_doc(h.doc_id)?;
                let next = i32::try_from(values.len()).unwrap_or(i32::MAX);
                let g = *numbered.entry(value).or_insert_with_key(|v| {
                    values.push(v.clone());
                    next
                });
                all.push((
                    g,
                    MergedHit(ScoreDoc {
                        doc_id: h.doc_id.saturating_add(seg.doc_base),
                        score: h.score,
                    }),
                ));
            }
        }
        all.sort_unstable_by_key(|x| std::cmp::Reverse(x.1));
        let mut top = GroupTop::new(k, per_group);
        for (g, h) in all {
            top.offer(g, h);
        }
        Ok(top)
    };
    // Several documents a group: the best groups found by their best
    // document first, then every document of those groups scored in every
    // segment. A walk bounded by the worst document the groups hold ends
    // far later than one bounded by their best, and the groups' members
    // are few next to the index's; when they are not (more than an eighth
    // of it), the walk keeps every group's documents itself.
    let leaf_columns = leaves.iter().all(|&i| columns[i].is_some());
    if per_group > 1 && leaf_columns {
        let found = run(1, None, &mut values)?;
        let best: Vec<CollapseValue> = found
            .into_groups()
            .into_iter()
            .filter_map(|(g, _)| usize::try_from(g).ok().and_then(|g| values.get(g)).cloned())
            .collect();
        let mut fills: Vec<(GroupMembers<'_>, Vec<i32>)> = Vec::with_capacity(leaves.len()); // alloc-ok: one per leaf
        let mut members = 0usize;
        for &i in &leaves {
            let Some(column) = columns[i].as_ref() else {
                continue;
            };
            let mut local = Vec::with_capacity(best.len()); // alloc-ok: the k groups
            for v in &best {
                if let Some(id) = column.id_of(v)? {
                    local.push(id);
                }
            }
            if let Some(m) = column.members() {
                members = local
                    .iter()
                    .map(|&g| m.of(g).len())
                    .fold(members, usize::saturating_add);
                fills.push((m, local));
            }
        }
        if fills.len() == leaves.len() && members <= docs_total / 8 {
            let top = run(per_group, Some(&fills), &mut values)?;
            return Ok(top.into_sorted().into_iter().map(|h| h.0).collect());
        }
    }
    let top = run(per_group, None, &mut values)?;
    Ok(top.into_sorted().into_iter().map(|h| h.0).collect())
}

/// How deep [`top_hits`] searches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Depth {
    /// [`KnnFloatVectorQuery::search_effort`].
    pub(crate) effort: f32,
    /// Every segment scanned exhaustively, its index unused: the exact
    /// top hits.
    pub(crate) exact: bool,
    /// [`KnnFloatVectorQuery::exploration_slack`] over the best `k`, for a
    /// graph walk of a non-nested search.
    pub(crate) exploration_slack: Option<f32>,
    /// [`KnnFloatVectorQuery::native_ef_search`].
    pub(crate) native_ef_search: Option<usize>,
}

impl Depth {
    pub(crate) const AS_ASKED: Depth = Depth {
        effort: 1.0,
        exact: false,
        exploration_slack: None,
        native_ef_search: None,
    };
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn top_hits(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    nested: Option<(&dyn BitSetProducer, bool)>,
    ivf_nprobes: usize,
    buffers: &[BufferedVectors<'_>],
    depth: Depth,
) -> Result<Vec<ScoreDoc>> {
    if buffers.iter().any(|b| b.segments.end > segments.len()) {
        return Err(Error::MissingSegmentReader(format!(
            "KNN query on {field:?}: a buffer's segments outside the reader"
        )));
    }
    let buffered = |i: usize| buffers.iter().any(|b| b.segments.contains(&i));
    let filters = match filter {
        Some(f) => Some(vector_query::filter_bitsets(segments, f)?),
        None => None,
    };
    if let Some((parents, _)) = nested {
        parents.prepare(segments)?;
    }
    let mut opened = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    for (i, seg) in segments.iter().enumerate() {
        let Some(reader) = seg.reader else {
            return Err(Error::MissingSegmentReader(format!(
                "KNN query on {field:?}"
            )));
        };
        // A buffer's segments are searched through its graph: their own
        // vector readers are not opened.
        let vectors = if nested.is_none() && buffered(i) {
            None
        } else {
            open_leaf(reader, field)?
        };
        opened.push((reader, vectors));
    }
    let mut knn = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
                                                      // The segment each `knn` entry is, and (nested) its parent bit set.
    let mut leaves = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    let mut parent_sets = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    for (i, (seg, (reader, vectors))) in segments.iter().zip(&opened).enumerate() {
        let Some(vectors) = vectors else { continue };
        if nested.is_none() && buffered(i) {
            continue;
        }
        let filter = filters.as_ref().map(|f| &f[i]);
        let mut input = vectors.input(reader, seg.live_docs, filter);
        if depth.exact {
            // No index: every leaf is scanned exhaustively.
            input.hnsw = None;
        }
        knn.push(KnnSegment {
            vectors: input,
            doc_base: seg.doc_base,
        });
        leaves.push(i);
        if let Some((parents, _)) = nested {
            parent_sets.push(parents.bit_set(seg)?);
        }
    }
    if knn.is_empty() && (buffers.is_empty() || nested.is_some()) {
        return Ok(Vec::new());
    }
    // More candidates than the reader has documents find no more of them; the
    // bound keeps a request's `ef_search` from sizing the search's heaps.
    let docs = opened
        .iter()
        .map(|(reader, _)| usize::try_from(reader.max_doc).unwrap_or(0))
        .fold(0usize, usize::saturating_add)
        .max(1);
    // A search effort scales an IVF field's probes in each leaf, and any
    // other field's candidates (an HNSW graph's beam) here.
    let ivf = knn
        .iter()
        .any(|s| matches!(s.vectors.hnsw, Some(GraphReader::Ivf(_))));
    let (candidates, effort) = match depth.effort {
        e if e.is_finite() && e > 0.0 && e != 1.0 && !ivf => {
            let scaled = (candidates.max(k) as f64 * f64::from(e)).ceil() as usize;
            (scaled, 1.0)
        }
        e => (candidates, e),
    };
    let candidates = candidates.max(k).min(docs);
    let parents: Vec<Option<&FixedBitSet>> = parent_sets.iter().map(|b| b.as_deref()).collect();
    let mut hits = match (target, nested.is_some()) {
        _ if knn.is_empty() => Vec::new(),
        (KnnTarget::Float(t), false) => {
            let mut q = KnnFloatVectorQuery::new(field, t.clone(), candidates)?
                .with_ivf_nprobes(ivf_nprobes)
                .with_search_effort(effort)
                .with_native_ef_search(depth.native_ef_search);
            if let Some(slack) = depth.exploration_slack {
                q = q.with_exploration_slack(k, slack)?;
            }
            vector_query::search_knn_float_vector_query_multi_segment(&knn, &q)?
        }
        (KnnTarget::Byte(t), false) => {
            let mut q =
                KnnByteVectorQuery::new(field, t.clone(), candidates)?.with_search_effort(effort);
            if let Some(slack) = depth.exploration_slack {
                q = q.with_exploration_slack(k, slack)?;
            }
            vector_query::search_knn_byte_vector_query_multi_segment(&knn, &q)?
        }
        (KnnTarget::Float(t), true) => {
            let q = KnnFloatVectorQuery::new(field, t.clone(), candidates)?
                .with_ivf_nprobes(ivf_nprobes)
                .with_search_effort(effort)
                .with_native_ef_search(depth.native_ef_search);
            vector_query::search_diversifying_children_float_knn_multi_segment(&knn, &parents, &q)?
        }
        (KnnTarget::Byte(t), true) => {
            let q =
                KnnByteVectorQuery::new(field, t.clone(), candidates)?.with_search_effort(effort);
            vector_query::search_diversifying_children_byte_knn_multi_segment(&knn, &parents, &q)?
        }
    };
    if nested.is_none() && !buffers.is_empty() {
        let query = match target {
            KnnTarget::Float(t) => BufferQuery::Float32(t.clone()),
            KnnTarget::Byte(t) => BufferQuery::Byte(t.clone()),
        };
        lucene_index::live_timing::timed(
            lucene_index::live_timing::Phase::KnnBuffers,
            || -> Result<()> {
                for b in buffers {
                    hits.extend(buffer_hits(
                        b,
                        segments,
                        filters.as_deref(),
                        &query,
                        candidates,
                        ivf_nprobes,
                    )?);
                }
                Ok(())
            },
        )?;
        // `TopDocs.merge`'s order: the better score first, the lower doc on
        // a tie.
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.doc_id.cmp(&b.doc_id))
        });
    }
    hits.truncate(k);
    if !matches!(nested, Some((_, true))) {
        return Ok(hits);
    }
    let mut expanded = Vec::new();
    for ((seg, &leaf), parents) in knn.iter().zip(&leaves).zip(&parents) {
        let Some(parents) = parents else { continue };
        let Some(siblings) = siblings(&hits, seg, parents, filters.as_ref().map(|f| &f[leaf]))
        else {
            continue;
        };
        let (reader, vectors) = &opened[leaf];
        let Some(vectors) = vectors else { continue };
        let input = vectors.input(reader, segments[leaf].live_docs, Some(&siblings));
        let n = siblings.cardinality().max(1);
        let local = match target {
            KnnTarget::Float(t) => {
                let q = KnnFloatVectorQuery::new(field, t.clone(), n)?;
                vector_query::search_knn_float_vector_query(&input, &q)?
            }
            KnnTarget::Byte(t) => {
                let q = KnnByteVectorQuery::new(field, t.clone(), n)?;
                vector_query::search_knn_byte_vector_query(&input, &q)?
            }
        };
        expanded.extend(local.into_iter().map(|h| ScoreDoc {
            doc_id: h.doc_id.saturating_add(seg.doc_base),
            score: h.score,
        }));
    }
    // `TopDocs.merge`'s order: the better score first, the lower doc on a tie.
    expanded.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.doc_id.cmp(&b.doc_id))
    });
    Ok(expanded)
}

/// The best `candidates` of buffer `b` for `query`, as global doc ids:
/// the ordinals its segments' deletes and `filters` accept.
fn buffer_hits(
    b: &BufferedVectors<'_>,
    segments: &[OpenSegment<'_>],
    filters: Option<&[FixedBitSet]>,
    query: &BufferQuery,
    candidates: usize,
    ivf_nprobes: usize,
) -> Result<Vec<ScoreDoc>> {
    let segs = segments.get(b.segments.clone()).unwrap_or_default();
    // Each segment's first buffer document, then the end of the last.
    let mut starts = Vec::with_capacity(segs.len().saturating_add(1)); // alloc-ok: one per segment
    let mut at = 0i32;
    for seg in segs {
        starts.push(at);
        let max_doc = seg.reader.map_or(0, |r| r.max_doc);
        at = at.saturating_add(max_doc);
    }
    starts.push(at);
    let locate = |doc: i32| -> Option<(usize, i32)> {
        let j = starts.partition_point(|&s| s <= doc).checked_sub(1)?;
        (j < segs.len()).then(|| (j, doc.saturating_sub(starts[j])))
    };
    let masked = segs.iter().any(|s| s.live_docs.is_some()) || filters.is_some();
    let accept = if masked {
        let n = usize::try_from(b.count).unwrap_or(0);
        let mut bits = FixedBitSet::new(n);
        for ord in 0..n {
            let Some((j, local)) = b.index.doc(ord as i32).and_then(locate) else {
                continue;
            };
            let live = segs[j].live_docs.is_none_or(|l| l.get_doc(local));
            // FBS: `sets` is the slice of every segment's filter, not a bitset.
            let passes = filters
                .and_then(|sets| sets.get(b.segments.start.saturating_add(j)))
                .is_none_or(|f| f.get_doc(local));
            if live && passes {
                // FBS: `ord < n`, the bitset's length.
                bits.set(ord);
            }
        }
        Some(bits)
    } else {
        None
    };
    let hits = b
        .index
        .search(query, candidates, b.count, accept.as_ref(), ivf_nprobes)?;
    Ok(hits
        .into_iter()
        .filter_map(|(doc, score)| {
            let (j, local) = locate(doc)?;
            Some(ScoreDoc {
                doc_id: segs[j].doc_base.saturating_add(local),
                score,
            })
        })
        .collect())
}

/// k-NN's `GroupedNestedDocIdSetIterator`: in `seg`'s doc space, every child
/// of the parents of the `hits` that fall in it, and that pass `filter`.
/// `None` when no hit is in this segment.
fn siblings(
    hits: &[ScoreDoc],
    seg: &KnnSegment<'_>,
    parents: &FixedBitSet,
    filter: Option<&FixedBitSet>,
) -> Option<FixedBitSet> {
    let max_doc = usize::try_from(seg.vectors.max_doc).unwrap_or(0);
    let mut out: Option<FixedBitSet> = None;
    for hit in hits {
        let Some(local) = hit
            .doc_id
            .checked_sub(seg.doc_base)
            .and_then(|d| usize::try_from(d).ok())
            .filter(|&d| d < max_doc && d < parents.len())
        else {
            continue;
        };
        let Some(parent) = parents.next_set_bit(local) else {
            continue;
        };
        let first = match local.checked_sub(1) {
            Some(before) => parents
                .prev_set_bit(before)
                .map_or(0, |p| p.saturating_add(1)),
            None => 0,
        };
        let bits = out.get_or_insert_with(|| FixedBitSet::new(max_doc));
        for child in first..parent.min(bits.len()) {
            if filter.is_none_or(|f| f.get_doc(child as i32)) {
                bits.set(child);
            }
        }
    }
    out
}
