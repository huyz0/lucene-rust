//! The versions not sealed yet: their documents, postings and vectors in
//! memory.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};

use lucene_codecs::buffer_vectors::{BufferGraph, BufferVector};
use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
use lucene_codecs::postings_writer::TermPostings;
use lucene_index::concurrent_writer::LiveRequest;
use lucene_index::index_writer::VectorValue;
use lucene_search::live_segment::{LiveField, LiveSegment};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::document::{has_positions, Document, Schema};
use crate::versions::{Mask, Versions, Weight};
use crate::{Error, Result, Ts};

/// Lucene's own HNSW build parameters (`Lucene99HnswVectorsFormat`).
const HNSW_M: i32 = 16;
const HNSW_BEAM_WIDTH: i32 = 100;
const HNSW_SEED: u64 = 42;
/// Vectors inserted into a graph per hold of its lock.
const GRAPH_BATCH: usize = 64;
/// The most vectors a [`BufferGraph`] takes.
const MAX_VECTORS: usize = 1 << 24;

/// One term's buffered postings.
#[derive(Debug, Default)]
struct Postings {
    /// `(doc, freq)`, documents ascending.
    docs: Vec<(i32, i32)>,
    /// Every document's positions, end to end: `freq` of them each.
    positions: Vec<i32>,
}

#[derive(Debug, Default)]
struct FieldTerms {
    terms: HashMap<Box<[u8]>, Postings>,
    /// One per document; `0` where the document lacks the field.
    norms: Vec<i64>,
}

/// One buffered version.
#[derive(Debug)]
pub(crate) struct Entry {
    pub(crate) key: Vec<u8>,
    pub(crate) doc: Document,
    /// The key's previous version in this buffer.
    previous: Option<u32>,
}

#[derive(Default)]
struct Inner {
    /// By field number.
    fields: Vec<FieldTerms>,
    entries: Vec<Arc<Entry>>,
    /// Each key's newest version here.
    latest: HashMap<Vec<u8>, u32>,
    /// The versions outside this buffer that ended while it was active.
    ended_elsewhere: Vec<(Vec<u8>, Ts)>,
}

/// See the module documentation. Appended to by one thread at a time (the
/// index's writer lock) and read by any.
pub(crate) struct Buffer {
    schema: Arc<Schema>,
    inner: RwLock<Inner>,
    /// By field number, for vector fields.
    graphs: Vec<Option<BufferGraph>>,
    /// A sealed segment took over: the graphs are not grown any more.
    retired: AtomicBool,
    pub(crate) versions: Versions,
}

impl Buffer {
    pub(crate) fn new(schema: Arc<Schema>) -> Result<Self> {
        let graphs = schema
            .fields()
            .iter()
            .map(|f| {
                let dimension = usize::try_from(f.vector_dimension).unwrap_or(0);
                if dimension == 0 {
                    return Ok(None);
                }
                BufferGraph::new(
                    f.vector_encoding,
                    f.vector_similarity_function,
                    dimension,
                    HNSW_M,
                    HNSW_BEAM_WIDTH,
                    HNSW_SEED,
                )
                .map(Some)
            })
            .collect::<std::result::Result<_, _>>()?;
        let mut inner = Inner::default();
        inner
            .fields
            .resize_with(schema.fields().len(), FieldTerms::default);
        Ok(Buffer {
            versions: Versions::new(schema.fields().len()),
            schema,
            inner: RwLock::new(inner),
            graphs,
            retired: AtomicBool::new(false),
        })
    }

    /// A writer that panicked poisons the index's gate, which every reader
    /// passes first.
    fn read(&self) -> RwLockReadGuard<'_, Inner> {
        self.inner.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether another `n` documents fit, whatever vectors they have.
    pub(crate) fn has_room(&self, n: usize) -> bool {
        // `IndexWriter.MAX_DOCS` leaves room below `i32::MAX`; a buffer near
        // either is far past being worth sealing.
        let graphs = self.graphs.iter().flatten().map(BufferGraph::len);
        let vectors = usize::try_from(graphs.max().unwrap_or(0)).unwrap_or(usize::MAX);
        self.versions.len().saturating_add(n) < 1 << 30 && vectors.saturating_add(n) <= MAX_VECTORS
    }

    /// Nothing for a seal to write.
    pub(crate) fn is_empty(&self) -> bool {
        let inner = self.read();
        inner.entries.is_empty() && inner.ended_elsewhere.is_empty()
    }

    /// Adds a checked document ([`Schema::check`]) beginning at `begin`.
    pub(crate) fn push(&self, begin: Ts, key: Vec<u8>, doc: Document) -> Result<()> {
        let mut guard = self.inner.write().map_err(|_| Error::Poisoned)?;
        let inner = &mut *guard;
        let doc_id = u32::try_from(inner.entries.len()).map_err(|_| Error::Full)?;
        let id = i32::try_from(doc_id).map_err(|_| Error::Full)?;
        let mut weights = vec![Weight::default(); self.schema.fields().len()];
        for f in &doc.inverted {
            let number = usize::try_from(f.field_number).unwrap_or(usize::MAX);
            let (Some(field), Some(weight)) =
                (inner.fields.get_mut(number), weights.get_mut(number))
            else {
                continue; // refused by the check
            };
            if f.terms.is_empty() {
                continue; // no term: as Lucene, the document lacks the field
            }
            weight.present = true;
            for t in f.terms.iter() {
                weight.total_term_freq = weight.total_term_freq.saturating_add(i64::from(t.freq));
                weight.doc_freq = weight.doc_freq.saturating_add(1);
                // Looked up borrowed first: most terms are known, and a term
                // is only copied when it is new.
                let postings = match field.terms.get_mut(t.term) {
                    Some(p) => p,
                    None => field.terms.entry(t.term.into()).or_default(),
                };
                postings.docs.push((id, t.freq));
                postings.positions.extend_from_slice(t.positions);
            }
            let at = inner.entries.len();
            field.norms.resize(at, 0);
            field.norms.push(f.norm.unwrap_or(0));
        }
        for v in &doc.vectors {
            let graph = self
                .schema
                .number(&v.field_name)
                .and_then(|n| self.graphs.get(n))
                .and_then(Option::as_ref);
            if let Some(graph) = graph {
                graph.push(
                    id,
                    match &v.value {
                        VectorValue::Float32(f) => BufferVector::Float32(Arc::clone(f)),
                        VectorValue::Byte(b) => BufferVector::Byte(Arc::clone(b)),
                    },
                )?;
            }
        }
        let previous = inner.latest.insert(key.clone(), doc_id);
        inner.entries.push(Arc::new(Entry { key, doc, previous }));
        self.versions.push(begin, &weights);
        Ok(())
    }

    /// Records that `key`'s version in an older part ended at `ts`, for the
    /// next seal to write down: that part's files do not change.
    pub(crate) fn push_ended_elsewhere(&self, key: Vec<u8>, ts: Ts) -> Result<()> {
        let mut inner = self.inner.write().map_err(|_| Error::Poisoned)?;
        inner.ended_elsewhere.push((key, ts));
        Ok(())
    }

    pub(crate) fn ended_elsewhere(&self) -> Vec<(Vec<u8>, Ts)> {
        self.read().ended_elsewhere.clone()
    }

    pub(crate) fn entry(&self, doc: u32) -> Option<Arc<Entry>> {
        let inner = self.read();
        inner.entries.get(usize::try_from(doc).ok()?).cloned()
    }

    /// `key`'s versions here, newest first, until `stop` takes one.
    pub(crate) fn find(&self, key: &[u8], mut stop: impl FnMut(u32) -> bool) -> Option<u32> {
        let inner = self.read();
        let mut at = inner.latest.get(key).copied();
        while let Some(doc) = at {
            if stop(doc) {
                return Some(doc);
            }
            at = inner
                .entries
                .get(usize::try_from(doc).ok()?)
                .and_then(|e| e.previous);
        }
        None
    }

    /// Inserts pending vectors into the graphs. Until then searches score
    /// them one by one.
    pub(crate) fn maintain(&self) -> Result<()> {
        for graph in self.graphs.iter().flatten() {
            if graph.schedule() {
                let inserted = graph.insert_pending(GRAPH_BATCH);
                // Retiring a graph fails the insertion it interrupts.
                if !self.retired.load(Ordering::Acquire) {
                    inserted?;
                }
            }
        }
        Ok(())
    }

    /// Stops inserting into graphs a sealed segment replaced.
    pub(crate) fn retire(&self) {
        self.retired.store(true, Ordering::Release);
        for graph in self.graphs.iter().flatten() {
            graph.retire();
        }
    }

    /// The graph of vector field `number`.
    pub(crate) fn graph(&self, number: usize) -> Option<&BufferGraph> {
        self.graphs.get(number).and_then(Option::as_ref)
    }

    /// The visible documents' postings for `request`'s terms, as a segment.
    /// Its frequencies and statistics count nothing `mask` hides.
    pub(crate) fn live(&self, request: &LiveRequest, mask: &Mask) -> Result<LiveSegment> {
        let mut fields = Vec::with_capacity(request.fields.len());
        {
            let inner = self.read();
            for wanted in &request.fields {
                let Some(number) = self.schema.number(&wanted.field) else {
                    continue; // a field nobody has matches nothing
                };
                let (Some(info), Some(field), Some(totals)) = (
                    self.schema.fields().get(number),
                    inner.fields.get(number),
                    mask.totals.get(number),
                ) else {
                    continue;
                };
                let positions = wanted.positions && has_positions(info);
                let mut terms: Vec<&[u8]> = wanted.terms.iter().map(Vec::as_slice).collect();
                terms.sort_unstable();
                terms.dedup();
                let terms: Vec<TermPostings> = terms
                    .into_iter()
                    .filter_map(|t| {
                        let (term, postings) = field.terms.get_key_value(t)?;
                        visible_postings(term, postings, mask, positions)
                    })
                    .collect();
                fields.push(LiveField {
                    info: read_info(info, positions),
                    terms,
                    norms: (!info.omit_norms && info.index_options != IndexOptions::None).then(
                        || {
                            let n = field.norms.len().min(mask.len);
                            let mut norms = field.norms.get(..n).unwrap_or_default().to_vec();
                            norms.resize(mask.len, 0);
                            norms
                        },
                    ),
                    num_terms: i64::try_from(field.terms.len()).unwrap_or(i64::MAX),
                    sum_total_term_freq: totals.sum_total_term_freq,
                    sum_doc_freq: totals.sum_doc_freq,
                    doc_count: i32::try_from(totals.doc_count).unwrap_or(i32::MAX),
                });
            }
        }
        let max_doc = i32::try_from(mask.len).map_err(|_| Error::Full)?;
        Ok(LiveSegment::build(&fields, max_doc, &[])?)
    }

    /// How many of `graph`'s vectors belong to the first `len` documents, and
    /// which of those `accept` holds by document; `None` when `accept` says
    /// it by ordinal already.
    pub(crate) fn accepted_ordinals(
        graph: &BufferGraph,
        accept: &FixedBitSet,
        len: usize,
    ) -> (i32, Option<FixedBitSet>) {
        // Vectors appended since the mask was made are past the end of
        // `accept`, which the graph's searcher refuses: ordinals are in
        // document order, so leave them out by bisecting.
        let (mut count, mut end) = (0, graph.len());
        while count < end {
            let middle = count.midpoint(end);
            let doc = graph.doc(middle).and_then(|d| usize::try_from(d).ok());
            if doc.is_some_and(|d| d < len) {
                count = middle.saturating_add(1);
            } else {
                end = middle;
            }
        }
        let n = usize::try_from(count).unwrap_or(0);
        // Every document up to the last with a vector has one, so ordinals
        // are document ids.
        let last = count.saturating_sub(1);
        if graph.doc(last) == Some(last) {
            return (count, None);
        }
        let mut ordinals = FixedBitSet::new(n);
        for (ord, i) in (0..count).zip(0usize..) {
            let doc = graph.doc(ord).and_then(|d| usize::try_from(d).ok());
            if doc.is_some_and(|d| d < accept.len() && accept.get(d)) {
                // FBS: `i` pairs with an ordinal below `count`, its length.
                ordinals.set(i);
            }
        }
        (count, Some(ordinals))
    }
}

/// `info` as the encoded segment records it: without positions nobody reads,
/// which cost several times what documents and frequencies do.
fn read_info(info: &FieldInfo, positions: bool) -> FieldInfo {
    let mut info = info.clone();
    if has_positions(&info) && !positions {
        info.index_options = IndexOptions::DocsAndFreqs;
    }
    // Only its terms are encoded.
    info.vector_dimension = 0;
    info
}

/// `postings` restricted to `mask`; `None` when nothing is left.
fn visible_postings(
    term: &[u8],
    postings: &Postings,
    mask: &Mask,
    positions: bool,
) -> Option<TermPostings> {
    let mut out = TermPostings {
        term: term.to_vec(),
        ..TermPostings::default()
    };
    let mut at = 0usize;
    for &(doc, freq) in &postings.docs {
        let end = at.saturating_add(usize::try_from(freq).unwrap_or(0));
        if usize::try_from(doc).is_ok_and(|d| mask.sees(d)) {
            out.docs.push((doc, freq));
            if positions {
                out.positions
                    .push(postings.positions.get(at..end)?.to_vec());
            }
        }
        at = end;
    }
    (!out.docs.is_empty()).then_some(out)
}
