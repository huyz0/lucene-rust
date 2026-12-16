//! A segment's stored-fields files and the thread's run through their chunks.

use std::sync::{Arc, OnceLock};

use lucene_store::codec_util::ID_LENGTH;

use super::{Input, Result, SegmentReader, VisibleFields};

/// A segment's stored-fields files and their codec suffix.
pub(super) struct StoredFiles {
    pub(super) fdt: Arc<Input>,
    pub(super) fdx: Arc<Input>,
    pub(super) fdm: Arc<Input>,
    pub(super) suffix: String,
    /// Whether a prefetch advises the kernel to read each wanted chunk
    /// (`MADV_WILLNEED`): the `.fdt` was advised random, so a fault reads
    /// one page and a chunk would otherwise arrive a page at a time.
    pub(super) will_need_chunks: bool,
    /// The files' parsed metadata, once read, bound to no bytes: each read
    /// rebinds it to `fdt`/`fdx` (the reader borrows its files, and these
    /// are owned beside it).
    pub(super) meta: OnceLock<lucene_codecs::stored_fields::StoredFieldsReader<'static>>,
}

/// The largest `.fdt` chunk whose residency is checked before it is
/// advised in ([`StoredFiles::will_need_chunk`]).
const RESIDENT_CHECK_MAX: usize = 256 << 10;

pub(crate) fn next_stored_serial() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A thread's last stored-fields reads of one segment: the chunk decompressed whole once a read
/// follows another one close behind it, as Java's sequential reader keeps its `BlockState`, so a
/// fetch phase over hits in one chunk decompresses it once, not once per hit.
#[derive(Default)]
pub(super) struct SeqFetch {
    pub(super) serial: u64,
    pub(super) last_doc: i32,
    pub(super) chunk: Option<lucene_codecs::stored_fields::DecompressedChunk>,
}

/// [`SegmentReader::stored_run`]'s reads.
pub struct StoredRun<'a> {
    pub(super) segment: &'a SegmentReader,
    pub(super) last_doc: i32,
    pub(super) chunk: Option<lucene_codecs::stored_fields::DecompressedChunk>,
}

impl StoredRun<'_> {
    /// [`SegmentReader::visit_stored_document`] for `doc`: from the run's chunk when it holds the
    /// document, loading the chunk whole once the reads follow each other closely.
    ///
    /// # Errors
    /// Those of [`SegmentReader::visit_stored_document`].
    pub fn visit(
        &mut self,
        doc: i32,
        visitor: &mut dyn lucene_codecs::stored_fields::StoredFieldVisitor,
    ) -> Result<bool> {
        let seg = self.segment;
        let (None, Some(f)) = (&seg.simpletext, seg.stored.as_deref()) else {
            return seg.visit_stored_document(doc, visitor);
        };
        let near = self.last_doc >= 0 && (1..=SEQ_FETCH_GAP).contains(&doc.abs_diff(self.last_doc));
        self.last_doc = doc;
        if self.chunk.as_ref().is_none_or(|c| !c.contains(doc)) {
            self.chunk = if near {
                f.reader_for(&seg.segment_id, doc)?
                    .read_small_chunk(doc, SEQ_FETCH_MAX_CHUNK)?
            } else {
                None
            };
        }
        if let Some((n, bytes)) = self.chunk.as_ref().and_then(|c| c.document(doc)) {
            match &seg.hidden {
                None => lucene_codecs::stored_fields::visit_document(n, bytes, visitor)?,
                Some(hidden) => lucene_codecs::stored_fields::visit_document(
                    n,
                    bytes,
                    &mut VisibleFields {
                        inner: visitor,
                        hidden,
                    },
                )?,
            }
            return Ok(true);
        }
        seg.visit_stored_document(doc, visitor)
    }
}

/// A read this close to the last one (documents ahead or behind: a descending sort reads a chunk backwards) is taken as a run through the chunk.
pub(super) const SEQ_FETCH_GAP: u32 = 8;
/// Chunks over this many plain bytes are read by document, whatever the run.
pub(super) const SEQ_FETCH_MAX_CHUNK: usize = 1 << 20;

thread_local! {
    pub(super) static SEQ_FETCH: std::cell::RefCell<SeqFetch> = std::cell::RefCell::new(SeqFetch::default());
}

/// How many recently prefetched chunks a thread remembers.
const RECENT_CHUNK_SLOTS: usize = 16;

thread_local! {
    /// The addresses of the `.fdt` chunks this thread prefetched last
    /// ([`StoredFiles::will_need_chunks`]): the fetch phase prefetches its
    /// documents and then reads them on the same thread, and a read of a
    /// chunk listed here skips advising it again. An address reused by a
    /// later mapping only skips a hint.
    static RECENT_CHUNKS: std::cell::Cell<[usize; RECENT_CHUNK_SLOTS]> =
        const { std::cell::Cell::new([usize::MAX; RECENT_CHUNK_SLOTS]) };
}

impl StoredFiles {
    /// [`Self::reader`] for reading `doc`, its chunk first advised in
    /// ([`Self::will_need_chunks`]) where the `.fdt` is advised random: a
    /// read without a prefetch before it (a get by id, a script) then still
    /// reads the chunk in one read rather than a page per fault. A chunk
    /// this thread just prefetched is not looked at again.
    pub(super) fn reader_for(
        &self,
        segment_id: &[u8; ID_LENGTH],
        doc: i32,
    ) -> Result<lucene_codecs::stored_fields::StoredFieldsReader<'_>> {
        let reader = self.reader(segment_id)?;
        if self.will_need_chunks {
            if let Some(range) = reader.chunk_range(doc)? {
                let at = (self.fdt.as_ptr() as usize).wrapping_add(range.start);
                if !RECENT_CHUNKS.with(|r| r.get().contains(&at)) {
                    self.will_need_chunk(range)?;
                }
            }
        }
        // A large chunk is advised (or fetched) only up to its head: the
        // reader advises the rest ahead of the bytes it decompresses.
        if self.will_need_chunks || matches!(*self.fdt, Input::External(_)) {
            return Ok(reader.with_read_ahead(&self.fdt));
        }
        Ok(reader)
    }

    /// Advises the kernel to read the `.fdt` chunks holding `docs` in
    /// ([`Self::will_need_chunk`]), and remembers them for this thread's
    /// reads that follow ([`Self::reader_for`]).
    pub(super) fn will_need_chunks(
        &self,
        segment_id: &[u8; ID_LENGTH],
        docs: &[i32],
    ) -> Result<()> {
        for range in self.reader(segment_id)?.chunk_ranges(docs)? {
            let at = (self.fdt.as_ptr() as usize).wrapping_add(range.start);
            self.will_need_chunk(range)?;
            RECENT_CHUNKS.with(|r| {
                let mut recent = r.get();
                recent.rotate_right(1);
                recent[0] = at;
                r.set(recent);
            });
        }
        Ok(())
    }

    /// `MADV_WILLNEED` over one `.fdt` chunk, so it arrives in one read: the
    /// file is advised random, and a fault would read it a page at a time.
    /// A chunk of at most [`RESIDENT_CHECK_MAX`] bytes already in memory is
    /// left alone (one `mincore`); a larger one is always advised, its
    /// decoding dwarfing the call.
    fn will_need_chunk(&self, range: std::ops::Range<usize>) -> Result<()> {
        let range = lucene_codecs::stored_fields::StoredFieldsReader::advised_range(range);
        if range.len() <= RESIDENT_CHECK_MAX && self.fdt.is_resident(range.start, range.len()) {
            return Ok(());
        }
        Ok(self.fdt.will_need(range.start, range.len())?)
    }

    /// A reader over the files, the metadata parsed on first use and kept.
    pub(super) fn reader(
        &self,
        segment_id: &[u8; ID_LENGTH],
    ) -> Result<lucene_codecs::stored_fields::StoredFieldsReader<'_>> {
        let meta = match self.meta.get() {
            Some(m) => m,
            None => {
                let opened = lucene_codecs::stored_fields::open(
                    &self.fdt,
                    &self.fdx,
                    &self.fdm,
                    segment_id,
                    &self.suffix,
                )?;
                self.meta.get_or_init(|| opened.rebind(&[], &[]))
            }
        };
        Ok(meta.rebind(&self.fdt, &self.fdx))
    }
}

impl std::fmt::Debug for StoredFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredFiles")
            .field("suffix", &self.suffix)
            .field("meta_read", &self.meta.get().is_some())
            .finish_non_exhaustive()
    }
}
