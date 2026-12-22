//! A buffer's documents encoded for searches, in runs that later searches
//! with the same terms reuse.
//!
//! Scoring runs on codec structures, so a search first encodes the postings
//! of its terms ([`LiveSegment`]). A run is encoded whole, whichever of its
//! documents are visible, so any snapshot can read it: the snapshot's mask
//! hides the rest, and the term statistics are corrected by what it hides.
//! After a commit only the documents past the last run, and the small runs
//! before them, are read and encoded.
//!
//! Points do not depend on the terms searched for, so their runs are kept
//! apart, by field, for whatever text query comes with the next range. For
//! that, runs of requests with points end at the same documents whichever
//! request made them ([`aligned`]).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lucene_index::concurrent_writer::{FieldTotals, LiveRequest};
use lucene_search::live_segment::{tail_segment, LiveSegment};
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::buffer::Buffer;
use crate::versions::Mask;
use crate::{Error, Result};

mod points;
mod request;
use points::Points;
pub(crate) use request::Request;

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

/// What the runs kept of a buffer of `docs` documents may take.
fn most_bytes(docs: usize) -> usize {
    docs.saturating_mul(BYTES_PER_DOC).max(LEAST_BYTES)
}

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
pub(crate) fn terms(request: &Request) -> Terms {
    let mut out: Terms = request
        .live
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
    /// For a request with points.
    pub(crate) points: Option<Arc<Points>>,
    /// By position in the request's [`terms`]; only terms it has.
    docs: Vec<(usize, Docs)>,
}

impl Chunk {
    /// `live` is `request`'s, its patterns replaced by terms ([`expand`]).
    fn build(
        buffer: &Buffer,
        request: &Request,
        live: &LiveRequest,
        terms: &Terms,
        (start, end): (usize, usize),
    ) -> Result<Self> {
        let first = i32::try_from(start).map_err(|_| Error::Full)?;
        let last = i32::try_from(end).map_err(|_| Error::Full)?;
        let points = match &request.points {
            None => None,
            Some(fields) => Some(buffer.chunks.points(buffer, fields, (start, end))?),
        };
        let read = buffer.postings(first..last, live)?;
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
            points,
            docs,
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Without its points: other requests share them, and what is kept of
    /// them is bounded apart.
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

/// The terms a field's patterns match, of the first `seen` it got.
#[derive(Clone, Default)]
struct Matched {
    seen: u32,
    terms: Vec<Vec<u8>>,
}

/// What a search reuses of an earlier one with the same request.
#[derive(Clone, Default)]
struct Kept {
    chunks: Vec<Arc<Chunk>>,
    /// For each of the request's fields with patterns, in order. A buffer
    /// only ever gets more terms, so a search looks at the new ones alone.
    matched: Vec<Matched>,
}

struct Entry {
    request: Request,
    kept: Kept,
}

/// The points of some fields, by the documents of the run.
struct PointsEntry {
    fields: Vec<i32>,
    runs: Vec<((usize, usize), Arc<Points>)>,
}

/// The runs kept for the last few requests, the latest last.
#[derive(Default)]
pub(crate) struct Chunks {
    requests: Mutex<Vec<Entry>>,
    points: Mutex<Vec<PointsEntry>>,
}

/// `request` with the terms its patterns match in `buffer` instead of them;
/// `matched` has those found before, and gets the rest.
fn expand(buffer: &Buffer, request: &LiveRequest, matched: &mut Vec<Matched>) -> LiveRequest {
    let mut request = request.clone();
    let fields = request.fields.iter_mut().filter(|f| !f.patterns.is_empty());
    for (i, field) in fields.enumerate() {
        if matched.len() <= i {
            matched.push(Matched::default());
        }
        let Some(m) = matched.get_mut(i) else {
            continue; // just added
        };
        let patterns = std::mem::take(&mut field.patterns);
        let (new, seen) = buffer.matching(&field.field, &patterns, m.seen);
        m.terms.extend(new);
        m.seen = seen;
        field.terms.extend_from_slice(&m.terms);
    }
    request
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

/// The runs up to `len` for a request with points: whole ones of
/// [`LARGEST`], then ever smaller powers of two down to [`SMALLEST`], and the
/// rest. Longer buffers have the same runs, but for the last few, which go
/// into larger ones as it grows.
fn aligned(len: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (mut start, mut size) = (0usize, LARGEST);
    while start < len {
        let rest = len.saturating_sub(start);
        while size > rest && size > SMALLEST {
            size >>= 1;
        }
        let end = start.saturating_add(size).min(len);
        out.push((start, end));
        start = end;
    }
    out
}

/// How many of the latest of `entries` stay, given the bytes of each: up to
/// [`REQUESTS`] and `most` bytes, but always the last one.
fn latest(entries: impl DoubleEndedIterator<Item = usize>, most: usize) -> usize {
    let mut held = 0usize;
    entries
        .rev()
        .take(REQUESTS)
        .take_while(|&bytes| {
            let before = held;
            held = held.saturating_add(bytes);
            before == 0 || held <= most
        })
        .count()
}

impl Chunks {
    /// Only whole entries are put in, so a panic elsewhere leaves it usable.
    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.requests.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, request: &Request) -> Kept {
        let mut entries = self.lock();
        match entries.iter().position(|e| e.request.same(request)) {
            Some(at) => {
                let entry = entries.remove(at);
                let kept = entry.kept.clone();
                entries.push(entry);
                kept
            }
            None => Kept::default(),
        }
    }

    fn put(&self, request: &Request, kept: Kept, docs: usize) {
        let reach = |c: &[Arc<Chunk>]| c.last().map_or(0, |c| c.end);
        let mut entries = self.lock();
        if let Some(at) = entries.iter().position(|e| e.request.same(request)) {
            if entries
                .get(at)
                .is_some_and(|e| reach(&e.kept.chunks) >= reach(&kept.chunks))
            {
                return; // another search went further
            }
            entries.remove(at);
        }
        entries.push(Entry {
            request: request.clone(),
            kept,
        });
        let bytes = |e: &Entry| {
            let terms = e.kept.matched.iter().flat_map(|m| &m.terms);
            let terms = terms.map(|t| t.capacity().saturating_add(size_of::<Vec<u8>>()));
            let chunks = e.kept.chunks.iter().map(|c| c.bytes());
            chunks.chain(terms).fold(0, usize::saturating_add)
        };
        let keep = latest(entries.iter().map(bytes), most_bytes(docs));
        let drop = entries.len().saturating_sub(keep);
        entries.drain(..drop);
    }

    /// Where the runs kept of `fields`' points end.
    fn reach(&self, fields: &[i32]) -> usize {
        let entries = self.points.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = entries.iter().find(|e| e.fields == fields);
        let ends = entry.iter().flat_map(|e| &e.runs).map(|((_, end), _)| *end);
        ends.max().unwrap_or(0)
    }

    /// The points of `fields` in documents `run` of `buffer`, whose cache
    /// this is.
    fn points(&self, buffer: &Buffer, fields: &[i32], run: (usize, usize)) -> Result<Arc<Points>> {
        let lock = || self.points.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = |entries: &[PointsEntry]| {
            let entry = entries.iter().find(|e| e.fields == fields)?;
            let found = entry.runs.iter().find(|(r, _)| *r == run)?;
            Some(Arc::clone(&found.1))
        };
        if let Some(points) = kept(&lock()) {
            return Ok(points);
        }
        let (start, end) = run;
        let docs = i32::try_from(start).map_err(|_| Error::Full)?
            ..i32::try_from(end).map_err(|_| Error::Full)?;
        let packed = buffer.packed_points(docs, fields)?;
        let points = Arc::new(Points::build(packed, end.saturating_sub(start))?);
        let mut entries = lock();
        let at = entries.iter().position(|e| e.fields == fields);
        let mut entry = at.map_or_else(
            || PointsEntry {
                fields: fields.to_vec(),
                runs: Vec::new(),
            },
            |at| entries.remove(at),
        );
        // The smaller ones it takes in; another search may have made it too.
        entry.runs.retain(|((s, e), _)| *e <= start || end <= *s);
        entry.runs.push((run, Arc::clone(&points)));
        entries.push(entry);
        let bytes = |e: &PointsEntry| {
            let each = e.runs.iter().map(|(_, p)| p.bytes());
            each.fold(0, usize::saturating_add)
        };
        let most = most_bytes(buffer.versions.len());
        let keep = latest(entries.iter().map(bytes), most);
        let drop = entries.len().saturating_sub(keep);
        entries.drain(..drop);
        Ok(points)
    }

    /// The runs holding what `mask` shows of `buffer`, whose cache this is.
    pub(crate) fn view(
        &self,
        buffer: &Buffer,
        request: &Request,
        terms: &Terms,
        mask: &Mask,
    ) -> Result<Vec<View>> {
        let Kept {
            mut chunks,
            mut matched,
        } = self.get(request);
        if chunks.last().map_or(0, |c| c.end) < mask.len {
            let kept: Vec<(usize, usize)> = chunks.iter().map(|c| (c.start, c.end)).collect();
            let runs = if let Some(fields) = &request.points {
                // As far as a later snapshot had them: the mask hides the
                // rest, and the points made for it stay.
                let mut runs = aligned(self.reach(fields).max(mask.len));
                let stay = kept.iter().zip(&runs).take_while(|(k, r)| k == r).count();
                chunks.truncate(stay);
                runs.drain(..stay);
                runs
            } else {
                let (start, stay) = next_run(&kept, mask.len);
                chunks.truncate(stay);
                let starts = (start..mask.len).step_by(LARGEST);
                starts
                    .map(|s| (s, s.saturating_add(LARGEST).min(mask.len)))
                    .collect()
            };
            let live = expand(buffer, &request.live, &mut matched);
            for run in runs {
                let chunk = Chunk::build(buffer, request, &live, terms, run)?;
                chunks.push(Arc::new(chunk));
            }
            // Room by the whole buffer, however old this snapshot is.
            let kept = Kept {
                chunks: chunks.clone(),
                matched,
            };
            self.put(request, kept, buffer.versions.len());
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
