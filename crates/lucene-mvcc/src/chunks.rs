//! A buffer's documents encoded for searches, in runs that later searches
//! with the same terms reuse.
//!
//! Scoring runs on codec structures, so a search first encodes the postings
//! of its terms ([`LiveSegment`]). A run is encoded whole, whichever of its
//! documents are visible, so any snapshot can read it: the snapshot's mask
//! hides the rest, and the term statistics are corrected by what it hides.
//! After a commit only the documents past the last run, and the small runs
//! before them, are read and encoded.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lucene_index::concurrent_writer::{FieldTotals, LiveRequest};
use lucene_search::live_segment::{tail_segment, LiveSegment};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::buffer::Buffer;
use crate::versions::Mask;
use crate::{Error, Result};

/// Runs of fewer documents are encoded again with what follows them.
const SMALLEST: usize = 1024;
/// Runs have at most this many documents: a commit waits while the postings
/// of one are read.
const LARGEST: usize = 1 << 16;
/// How many requests' runs a buffer keeps.
const REQUESTS: usize = 8;
/// What the kept runs may take, for each of the buffer's documents (of a few
/// hundred bytes) and at least.
const BYTES_PER_DOC: usize = 64;
const LEAST_BYTES: usize = 1 << 20;

/// The documents of a run with some term, numbered from its start.
#[derive(Debug)]
enum Docs {
    Few(Vec<u32>),
    /// A bit per document of the run: smaller past one in 32.
    Many(Vec<u64>),
}

impl Docs {
    fn new(docs: impl ExactSizeIterator<Item = usize>, len: usize) -> Self {
        if docs.len().saturating_mul(32) <= len {
            return Docs::Few(docs.filter_map(|d| u32::try_from(d).ok()).collect());
        }
        let mut words = vec![0u64; len.div_ceil(64)];
        for d in docs {
            if let Some(word) = words.get_mut(d >> 6) {
                *word |= 1 << (d & 63);
            }
        }
        Docs::Many(words)
    }

    /// How many of them `live` leaves out.
    fn hidden(&self, live: &FixedBitSet) -> i64 {
        let n = match self {
            Docs::Few(docs) => docs
                .iter()
                .filter_map(|&d| usize::try_from(d).ok())
                .filter(|&d| d < live.len() && !live.get(d))
                .count(),
            Docs::Many(words) => words
                .iter()
                .zip(live.words())
                .map(|(d, l)| (d & !l).count_ones() as usize)
                .fold(0, usize::saturating_add),
        };
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    fn bytes(&self) -> usize {
        match self {
            Docs::Few(d) => d.capacity().saturating_mul(4),
            Docs::Many(w) => w.capacity().saturating_mul(8),
        }
    }
}

/// The terms a request reads, in order.
pub(crate) type Terms = Vec<(String, Vec<u8>)>;

/// Each of `request`'s terms once, ordered by field and term.
pub(crate) fn terms(request: &LiveRequest) -> Terms {
    let mut out: Terms = request
        .fields
        .iter()
        .flat_map(|f| f.terms.iter().map(|t| (f.field.clone(), t.clone())))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Documents `start..end` of a buffer, encoded.
pub(crate) struct Chunk {
    pub(crate) start: usize,
    end: usize,
    pub(crate) segment: LiveSegment,
    /// By position in the request's [`terms`]; only terms it has.
    docs: Vec<(usize, Docs)>,
}

impl Chunk {
    fn build(
        buffer: &Buffer,
        request: &LiveRequest,
        terms: &Terms,
        (start, end): (usize, usize),
    ) -> Result<Self> {
        let first = i32::try_from(start).map_err(|_| Error::Full)?;
        let last = i32::try_from(end).map_err(|_| Error::Full)?;
        let read = buffer.postings(first..last, request)?;
        let mut docs = Vec::new();
        for field in &read.fields {
            for t in &field.terms {
                let at = terms.binary_search_by(|(f, term)| {
                    (f.as_str(), term.as_slice()).cmp(&(field.info.name.as_str(), &t.term))
                });
                let of = t
                    .docs
                    .iter()
                    .map(|&(d, _)| usize::try_from(d.saturating_sub(first)).unwrap_or(usize::MAX));
                docs.extend(
                    at.ok()
                        .map(|at| (at, Docs::new(of, end.saturating_sub(start)))),
                );
            }
        }
        Ok(Chunk {
            start,
            end,
            // The search is given exact statistics: these are not read.
            segment: tail_segment(read, first, &|_| FieldTotals::default())?,
            docs,
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    fn bytes(&self) -> usize {
        self.docs
            .iter()
            .map(|(_, d)| d.bytes())
            .fold(self.segment.encoded_bytes(), usize::saturating_add)
    }

    /// Its documents `mask` shows.
    fn live(&self, mask: &Mask) -> FixedBitSet {
        // The mask may have fewer documents than the run: none of those is
        // visible. It has no bit set past its own.
        let words = mask.bits.words();
        let (at, shift) = (self.start >> 6, self.start & 63);
        let word = |i: usize| words.get(i).copied().unwrap_or(0);
        let len = self.len();
        let mut out: Vec<u64> = (at..at.saturating_add(len.div_ceil(64)))
            .map(|i| match shift {
                0 => word(i),
                s => (word(i) >> s) | (word(i.saturating_add(1)) << (64usize.saturating_sub(s))),
            })
            .collect();
        if let (Some(last), rest @ 1..) = (out.last_mut(), len & 63) {
            *last &= u64::MAX >> (64usize.saturating_sub(rest));
        }
        FixedBitSet::from_words(out, len)
    }
}

/// One run as a snapshot reads it.
pub(crate) struct View {
    pub(crate) chunk: Arc<Chunk>,
    /// `None` when it shows every document.
    pub(crate) live: Option<FixedBitSet>,
}

struct Entry {
    request: LiveRequest,
    chunks: Vec<Arc<Chunk>>,
}

/// The runs kept for the last few requests, the latest last.
#[derive(Default)]
pub(crate) struct Chunks(Mutex<Vec<Entry>>);

/// Whether two requests read the same.
fn same(a: &LiveRequest, b: &LiveRequest) -> bool {
    // `live_request` never asks for patterns.
    a.fields.len() == b.fields.len()
        && a.fields
            .iter()
            .zip(&b.fields)
            .all(|(a, b)| a.field == b.field && a.positions == b.positions && a.terms == b.terms)
}

/// Where the runs up to `len` start again, given the `(start, end)` of those kept,
/// which go on from each other and end before `len`; and how many of them
/// stay. It takes in small ones and those less than twice its size, so a
/// buffer has few runs and each document is encoded a few times.
fn next_run(kept: &[(usize, usize)], len: usize) -> (usize, usize) {
    let mut start = kept.last().map_or(0, |c| c.1);
    let mut stay = kept.len();
    for &(from, to) in kept.iter().rev() {
        let (size, new) = (to.saturating_sub(from), len.saturating_sub(start));
        if size >= LARGEST || (size >= SMALLEST && size >= new.saturating_mul(2)) {
            break;
        }
        start = from;
        stay = stay.saturating_sub(1);
    }
    (start, stay)
}

impl Chunks {
    /// Only whole entries are put in, so a panic elsewhere leaves it usable.
    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, request: &LiveRequest) -> Vec<Arc<Chunk>> {
        let mut entries = self.lock();
        match entries.iter().position(|e| same(&e.request, request)) {
            Some(at) => {
                let entry = entries.remove(at);
                let chunks = entry.chunks.clone();
                entries.push(entry);
                chunks
            }
            None => Vec::new(),
        }
    }

    fn put(&self, request: &LiveRequest, chunks: Vec<Arc<Chunk>>, docs: usize) {
        let reach = |c: &[Arc<Chunk>]| c.last().map_or(0, |c| c.end);
        let mut entries = self.lock();
        if let Some(at) = entries.iter().position(|e| same(&e.request, request)) {
            if entries
                .get(at)
                .is_some_and(|e| reach(&e.chunks) >= reach(&chunks))
            {
                return; // another search went further
            }
            entries.remove(at);
        }
        entries.push(Entry {
            request: request.clone(),
            chunks,
        });
        let most = docs.saturating_mul(BYTES_PER_DOC).max(LEAST_BYTES);
        let mut held = 0usize;
        // Counted from the latest, which stays whatever its size.
        let keep = entries
            .iter()
            .rev()
            .take(REQUESTS)
            .take_while(|e| {
                let before = held;
                held = e
                    .chunks
                    .iter()
                    .map(|c| c.bytes())
                    .fold(held, usize::saturating_add);
                before == 0 || held <= most
            })
            .count();
        let drop = entries.len().saturating_sub(keep);
        entries.drain(..drop);
    }

    /// The runs holding what `mask` shows of `buffer`, whose cache this is.
    pub(crate) fn view(
        &self,
        buffer: &Buffer,
        request: &LiveRequest,
        terms: &Terms,
        mask: &Mask,
    ) -> Result<Vec<View>> {
        let mut chunks = self.get(request);
        if chunks.last().map_or(0, |c| c.end) < mask.len {
            let kept: Vec<(usize, usize)> = chunks.iter().map(|c| (c.start, c.end)).collect();
            let (start, stay) = next_run(&kept, mask.len);
            chunks.truncate(stay);
            let mut start = start;
            while start < mask.len {
                let end = start.saturating_add(LARGEST).min(mask.len);
                let run = Chunk::build(buffer, request, terms, (start, end))?;
                chunks.push(Arc::new(run));
                start = end;
            }
            // Room by the whole buffer, however old this snapshot is.
            self.put(request, chunks.clone(), buffer.versions.len());
        }
        Ok(chunks
            .into_iter()
            .take_while(|c| c.start < mask.len)
            .filter_map(|chunk| {
                let live = chunk.live(mask);
                match live.cardinality() {
                    0 => None,
                    n if n == chunk.len() => Some(View { chunk, live: None }),
                    _ => Some(View {
                        chunk,
                        live: Some(live),
                    }),
                }
            })
            .collect())
    }
}

/// How many documents with each term the runs in `views` hide.
pub(crate) fn hidden<'a>(terms: &Terms, views: impl Iterator<Item = &'a View>) -> Vec<i64> {
    let mut out = vec![0i64; terms.len()];
    for view in views {
        let Some(live) = &view.live else {
            continue;
        };
        for (at, docs) in &view.chunk.docs {
            if let Some(n) = out.get_mut(*at) {
                *n = n.saturating_add(docs.hidden(live));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
