//! The versions not sealed yet: their postings, keys and vectors in memory.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};

use lucene_codecs::buffer_vectors::{BufferGraph, BufferVector};
use lucene_codecs::points::PackedPointsField;
use lucene_index::concurrent_writer::{LiveBuffer, LivePattern, LiveRequest, VersionBuffer};
use lucene_index::index_writer::{BufferedDocument, DocumentVector};
use lucene_index::index_writer::{
    ExplicitDocument, ExplicitFields, LazyDocValues, LeanParts, VectorValue,
};
use lucene_util::fixed_bit_set::FixedBitSet;
use lucene_util::string_helper::murmurhash3_x64_128;

use crate::chunks::Chunks;
use crate::document::{Document, Schema};
use crate::sealed::record::Id;
use crate::versions::{Versions, Weight};
use crate::{Error, Result, Ts};

/// Lucene's own HNSW build parameters (`Lucene99HnswVectorsFormat`).
const HNSW_M: i32 = 16;
const HNSW_BEAM_WIDTH: i32 = 100;
const HNSW_SEED: u64 = 42;
/// Vectors inserted into a graph per hold of its lock.
const GRAPH_BATCH: usize = 64;
/// The most vectors a [`BufferGraph`] takes.
const MAX_VECTORS: usize = 1 << 24;

/// The documents one commit adds, checked ([`Schema::check`]).
#[derive(Default)]
pub(crate) struct Batch {
    keys: Vec<Vec<u8>>,
    docs: Vec<ExplicitDocument>,
    vectors: Vec<Vec<DocumentVector>>,
}

impl Batch {
    pub(crate) fn push(&mut self, key: Vec<u8>, doc: Document) {
        self.keys.push(key);
        self.docs.push(ExplicitDocument {
            stored: Vec::new(),
            fields: ExplicitFields {
                inverted: doc.inverted,
                points: doc.points,
                doc_values: doc.doc_values,
                ..ExplicitFields::default()
            },
        });
        self.vectors.push(doc.vectors);
    }
}

/// Each document's key, and the documents of a key.
#[derive(Default)]
struct Keys {
    bytes: Vec<u8>,
    /// Where each document's key ends in `bytes`.
    ends: Vec<usize>,
    /// By a key's hash, the newest document with one of that hash.
    newest: HashMap<u64, u32>,
    /// Each document's predecessor with a key of the same hash; itself for
    /// none.
    previous: Vec<u32>,
}

/// The heap of `n` values side by side.
pub(crate) fn held<T>(n: usize) -> usize {
    n.saturating_mul(size_of::<T>())
}

/// The heap of a map with room for `n` entries: `std`'s keeps a byte more for
/// each, and fills at most seven slots of eight.
pub(crate) fn held_by_map<K, V>(n: usize) -> usize {
    let entry = size_of::<(K, V)>().saturating_add(1);
    n.saturating_add(n / 7).saturating_mul(entry)
}

/// The heap of a vector: its values, and what shares and holds them.
fn heap(vector: &VectorValue) -> usize {
    const SHARED: usize = 5 * size_of::<usize>();
    let values = match vector {
        VectorValue::Float32(v) => held::<f32>(v.capacity()),
        VectorValue::Byte(v) => v.capacity(),
    };
    values.saturating_add(SHARED)
}

impl Keys {
    fn bytes(&self) -> usize {
        [
            held::<usize>(self.ends.capacity()),
            held::<u32>(self.previous.capacity()),
            held_by_map::<u64, u32>(self.newest.capacity()),
        ]
        .into_iter()
        .fold(self.bytes.capacity(), usize::saturating_add)
    }

    fn hash(&self, key: &[u8]) -> u64 {
        std::hash::BuildHasher::hash_one(self.newest.hasher(), key)
    }

    fn push(&mut self, key: &[u8], doc: u32) {
        let previous = self.newest.insert(self.hash(key), doc).unwrap_or(doc);
        self.previous.push(previous);
        self.bytes.extend_from_slice(key);
        self.ends.push(self.bytes.len());
    }

    fn get(&self, doc: u32) -> Option<&[u8]> {
        let at = usize::try_from(doc).ok()?;
        let end = *self.ends.get(at)?;
        let start = at
            .checked_sub(1)
            .map_or(Some(0), |p| self.ends.get(p).copied())?;
        self.bytes.get(start..end)
    }

    /// `key`'s documents, newest first.
    fn documents<'a>(&'a self, key: &'a [u8]) -> impl Iterator<Item = u32> + 'a {
        let newest = self.newest.get(&self.hash(key)).copied();
        std::iter::successors(newest, |&doc| {
            let previous = *self.previous.get(usize::try_from(doc).ok()?)?;
            (previous != doc).then_some(previous)
        })
        .filter(move |&doc| self.get(doc) == Some(key))
    }
}

struct Inner {
    storage: VersionBuffer,
    keys: Keys,
    /// Each vector's document and field number, documents ascending. The
    /// graphs share the values.
    vectors: Vec<(u32, u32, VectorValue)>,
    /// The heap of those values.
    vector_bytes: usize,
    /// The versions outside this buffer that ended while it was active.
    ended_elsewhere: Vec<Ended>,
    /// The heap of their keys.
    ended_bytes: usize,
    /// Of every document's key and begin, in order.
    digest: u64,
}

impl Inner {
    fn ends_bytes(&self) -> usize {
        held::<Ended>(self.ended_elsewhere.capacity()).saturating_add(self.ended_bytes)
    }
}

/// A version outside a buffer that ended while it was active.
#[derive(Debug, Clone)]
pub(crate) struct Ended {
    pub(crate) key: Vec<u8>,
    pub(crate) end: Ts,
    /// Where it was then, if in a sealed segment.
    pub(crate) at: Option<(Id, u32)>,
}

/// `digest` with one more document. Written in files and compared between
/// nodes: it must stay what it is.
fn digest(digest: u64, key: &[u8], begin: Ts) -> u64 {
    let [low, high] = murmurhash3_x64_128(key, 0).map(i64::cast_unsigned);
    let mixed = (digest ^ low).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (mixed.rotate_left(29) ^ high ^ begin).wrapping_mul(0xBF58_476D_1CE4_E5B9)
}

/// See the module documentation. Appended to by one thread at a time (the
/// index's writer lock) and read by any.
pub(crate) struct Buffer {
    schema: Arc<Schema>,
    inner: RwLock<Inner>,
    /// By field number, for vector fields.
    graphs: Vec<Option<BufferGraph>>,
    /// A commit changed something, if only an end another segment has already.
    touched: AtomicBool,
    /// A sealed segment took over: the graphs are not grown any more.
    retired: AtomicBool,
    pub(crate) versions: Versions,
    /// What earlier searches encoded.
    pub(crate) chunks: Chunks,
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
        Ok(Buffer {
            versions: Versions::new(schema.fields().len()),
            inner: RwLock::new(Inner {
                storage: schema.new_storage(),
                keys: Keys::default(),
                vectors: Vec::new(),
                vector_bytes: 0,
                ended_elsewhere: Vec::new(),
                ended_bytes: 0,
                digest: 0,
            }),
            schema,
            graphs,
            touched: AtomicBool::new(false),
            retired: AtomicBool::new(false),
            chunks: Chunks::default(),
        })
    }

    /// A writer that panicked poisons the index's gate, which every reader
    /// passes first.
    fn read(&self) -> RwLockReadGuard<'_, Inner> {
        self.inner.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `batch` fits, whatever vectors it has.
    pub(crate) fn has_room(&self, batch: &Batch) -> bool {
        let n = batch.docs.len();
        // `IndexWriter.MAX_DOCS` leaves room below `i32::MAX`; a buffer near
        // either is far past being worth sealing.
        let graphs = self.graphs.iter().flatten().map(BufferGraph::len);
        let vectors = usize::try_from(graphs.max().unwrap_or(0)).unwrap_or(usize::MAX);
        self.versions.len().saturating_add(n) < 1 << 30
            && vectors.saturating_add(n) <= MAX_VECTORS
            && self.read().storage.has_room(&batch.docs)
    }

    /// The heap its documents take, with their keys, versions, vectors and
    /// graphs, and what it notes of the versions they ended elsewhere.
    pub(crate) fn bytes(&self) -> usize {
        let graphs = self.graphs.iter().flatten().map(BufferGraph::ram_bytes);
        let graphs = graphs.fold(self.versions.bytes(), usize::saturating_add);
        let inner = self.read();
        let vectors = held::<(u32, u32, VectorValue)>(inner.vectors.capacity());
        [
            inner.storage.ram_bytes(),
            inner.keys.bytes(),
            vectors,
            inner.vector_bytes,
            inner.ends_bytes(),
        ]
        .into_iter()
        .fold(graphs, usize::saturating_add)
    }

    /// The part of [`Self::bytes`] that is ends of versions elsewhere.
    pub(crate) fn ends_bytes(&self) -> usize {
        self.read().ends_bytes()
    }

    /// Nothing for a seal to write.
    pub(crate) fn is_empty(&self) -> bool {
        let inner = self.read();
        inner.storage.is_empty() && inner.ended_elsewhere.is_empty()
    }

    /// Notes that a commit was applied that was not here before.
    pub(crate) fn touch(&self) {
        self.touched.store(true, Ordering::Release);
    }

    /// Whether one was: the same for every node that applied the same log,
    /// as [`Self::is_empty`] need not be.
    pub(crate) fn touched(&self) -> bool {
        self.touched.load(Ordering::Acquire)
    }

    /// Adds documents beginning at `begin`.
    pub(crate) fn push(&self, begin: Ts, batch: Batch) -> Result<()> {
        let weights: Vec<Vec<Weight>> = batch.docs.iter().map(|d| self.weigh(d)).collect();
        let mut guard = self.inner.write().map_err(|_| Error::Poisoned)?;
        let inner = &mut *guard;
        let added = inner.storage.append(batch.docs)?;
        for (((id, key), vectors), weights) in
            added.zip(&batch.keys).zip(batch.vectors).zip(&weights)
        {
            let doc = id.cast_unsigned();
            for v in vectors {
                let Some(number) = self.schema.number(&v.field_name) else {
                    continue; // refused by the check
                };
                if let Some(graph) = self.graph(number) {
                    graph.push(
                        id,
                        match &v.value {
                            VectorValue::Float32(f) => BufferVector::Float32(Arc::clone(f)),
                            VectorValue::Byte(b) => BufferVector::Byte(Arc::clone(b)),
                        },
                    )?;
                }
                inner.vector_bytes = inner.vector_bytes.saturating_add(heap(&v.value));
                let number = u32::try_from(number).unwrap_or(u32::MAX);
                inner.vectors.push((doc, number, v.value));
            }
            inner.keys.push(key, doc);
            inner.digest = digest(inner.digest, key, begin);
            self.versions.push(begin, weights);
        }
        Ok(())
    }

    /// What `doc` adds to each field's statistics.
    fn weigh(&self, doc: &ExplicitDocument) -> Vec<Weight> {
        let mut weights = vec![Weight::default(); self.schema.fields().len()];
        for f in &doc.fields.inverted {
            let number = usize::try_from(f.field_number).unwrap_or(usize::MAX);
            if let Some(weight) = weights.get_mut(number) {
                // A field of no term adds nothing: as Lucene, the document
                // lacks it.
                weight.doc_freq = u32::try_from(f.terms.len()).unwrap_or(u32::MAX);
                weight.total_term_freq = f
                    .terms
                    .iter()
                    .map(|t| t.freq.cast_unsigned())
                    .fold(0, u32::saturating_add);
            }
        }
        weights
    }

    /// Records that a version in an older part ended, for the next seal to
    /// write down: that part's files do not change.
    pub(crate) fn push_ended_elsewhere(&self, ended: Ended) -> Result<()> {
        let mut inner = self.inner.write().map_err(|_| Error::Poisoned)?;
        inner.ended_bytes = inner.ended_bytes.saturating_add(ended.key.capacity());
        inner.ended_elsewhere.push(ended);
        Ok(())
    }

    pub(crate) fn ended_elsewhere(&self) -> Vec<Ended> {
        self.read().ended_elsewhere.clone()
    }

    /// The same for two buffers that took the same versions in the same
    /// order.
    pub(crate) fn digest(&self) -> u64 {
        self.read().digest
    }

    pub(crate) fn key(&self, doc: u32) -> Option<Vec<u8>> {
        self.read().keys.get(doc).map(<[u8]>::to_vec)
    }

    /// Gives `each` the keys of `docs`; false if one is not here. A commit to
    /// this buffer waits meanwhile.
    pub(crate) fn keys(&self, docs: &[u32], each: &mut dyn FnMut(&[u8])) -> bool {
        let inner = self.read();
        docs.iter()
            .all(|&doc| inner.keys.get(doc).map(&mut *each).is_some())
    }

    /// `key`'s versions here, newest first, until `stop` takes one.
    pub(crate) fn find(&self, key: &[u8], mut stop: impl FnMut(u32) -> bool) -> Option<u32> {
        self.read().keys.documents(key).find(|&doc| stop(doc))
    }

    /// Gives `write` the documents that `keep` takes, in order, and the storage
    /// they are in. A commit to this buffer would wait: it is not the active one.
    pub(crate) fn write<T>(
        &self,
        keep: impl Fn(u32) -> bool,
        write: impl FnOnce(&VersionBuffer, &mut dyn Iterator<Item = BufferedDocument>) -> T,
    ) -> T {
        let inner = self.read();
        let mut vectors = inner.vectors.iter().peekable();
        let mut documents = (0..inner.storage.len())
            .take(self.versions.len())
            .filter_map(|number| {
                let doc = number.cast_unsigned();
                let mut own = Vec::new();
                while let Some((_, field, value)) = vectors.next_if(|(d, _, _)| *d <= doc) {
                    let field = usize::try_from(*field).ok();
                    own.extend(field.and_then(|f| self.schema.fields().get(f)).map(|f| {
                        DocumentVector {
                            field_name: f.name.clone(),
                            value: value.clone(),
                        }
                    }));
                }
                keep(doc).then(|| BufferedDocument {
                    number,
                    more: ExplicitFields::default(),
                    vectors: own,
                })
            });
        write(&inner.storage, &mut documents)
    }

    /// Calls `f` with the key of each document that `keep` accepts, and when
    /// it begins, which `begins` has of all.
    pub(crate) fn rows(
        &self,
        begins: &[Ts],
        keep: impl Fn(u32) -> bool,
        f: &mut dyn FnMut(&[u8], Ts) -> Result<()>,
    ) -> Result<()> {
        let inner = self.read();
        for (doc, &begin) in (0u32..).zip(begins).filter(|(doc, _)| keep(*doc)) {
            f(inner.keys.get(doc).unwrap_or_default(), begin)?;
        }
        Ok(())
    }

    /// The postings of documents `docs`, whichever of them are visible.
    pub(crate) fn postings(&self, docs: Range<i32>, request: &LiveRequest) -> Result<LiveBuffer> {
        Ok(self.read().storage.read(docs, request)?)
    }

    /// The terms `patterns` match in `field` after the first `seen`, and how
    /// many it has: [`VersionBuffer::matching`].
    pub(crate) fn matching(
        &self,
        field: &str,
        patterns: &[LivePattern],
        seen: u32,
    ) -> (Vec<Vec<u8>>, u32) {
        self.read().storage.matching(field, patterns, seen)
    }

    /// The points `fields` of documents `docs`, numbered from the first.
    pub(crate) fn packed_points(
        &self,
        docs: Range<i32>,
        fields: &[i32],
    ) -> Result<Vec<PackedPointsField>> {
        Ok(self.read().storage.points(docs, fields)?)
    }

    /// The doc values `fields` of documents `docs`, numbered from the first.
    pub(crate) fn columns(
        &self,
        docs: Range<i32>,
        fields: &[i32],
    ) -> Result<(LeanParts, LazyDocValues)> {
        Ok(self.read().storage.columns(docs, fields)?)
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

#[cfg(test)]
mod tests {
    use super::digest;

    /// Nodes of two releases compare it.
    #[test]
    fn the_digest_stays_what_it_is() {
        let one = digest(0, b"a", 1);
        let two = digest(one, b"bc", 2);
        assert_eq!(
            (one, two),
            (10_535_903_128_621_974_256, 16_301_243_073_990_343_373)
        );
        assert_ne!(two, digest(digest(0, b"bc", 2), b"a", 1));
    }
}
