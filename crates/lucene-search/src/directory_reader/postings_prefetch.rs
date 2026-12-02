//! [`DirectoryReader::open_segments`], and a cold reader's first search
//! fetching every segment's postings ends at once.

use super::*;

impl DirectoryReader {
    /// Opens the per-segment `DocInput`/`PosInput`/`PayInput` values needed
    /// to build `OpenSegment`s -- see this module's doc comment for why this
    /// is a separate call from [`OpenedSegments::as_open_segments`].
    pub fn open_segments(&self) -> Result<OpenedSegments<'_>> {
        let mut doc_ins = Vec::with_capacity(self.segments.len());
        let mut pos_ins = Vec::with_capacity(self.segments.len());
        let mut pay_ins = Vec::with_capacity(self.segments.len());
        self.prefetch_postings_ends();
        for seg in &self.segments {
            if let Some(core) = &seg.simpletext {
                core.search_doc_values(&seg.segment_id)?;
                let forms = core.search_postings(&seg.segment_id)?;
                doc_ins.push(forms.doc.as_deref().map(DocInput::validated));
                pos_ins.push(forms.pos.as_deref().map(PosInput::validated));
                pay_ins.push(forms.pay.as_deref().map(PayInput::validated));
                continue;
            }
            // Validated the first time; each search after touches neither end
            // of the files (six cache lines a segment a search, all misses on
            // a busy node).
            let (doc_in, pos_in, pay_in) = seg.postings_inputs()?;
            doc_ins.push(doc_in);
            pos_ins.push(pos_in);
            pay_ins.push(pay_in);
        }
        Ok(OpenedSegments {
            readers: &self.segments,
            doc_ins,
            pos_ins,
            pay_ins,
            points_ins: Vec::new(),
        })
    }

    /// The bytes [`SegmentReader::postings_inputs`] validates the first time
    /// (each postings file's header and footer), of every segment not yet
    /// validated, announced to [`lucene_store::prefetch`] at once: a first
    /// search over a cold shard read by range then fetches them in one round
    /// trip instead of one a segment. A prefetch that fails is ignored; the
    /// validation reads the bytes itself and reports any error.
    fn prefetch_postings_ends(&self) {
        use std::sync::atomic::Ordering;
        let mut ranges: Vec<&[u8]> = Vec::new();
        for seg in &self.segments {
            if seg.simpletext.is_some() || seg.postings_validated.load(Ordering::Acquire) {
                continue;
            }
            for buf in [&seg.doc_buf, &seg.pos_buf, &seg.pay_buf]
                .into_iter()
                .flatten()
            {
                let bytes: &[u8] = buf;
                if !lucene_store::is_prefetchable(bytes) {
                    continue;
                }
                let head = bytes.len().min(POSTINGS_HEADER_PREFETCH);
                ranges.push(&bytes[..head]);
                let tail = bytes
                    .len()
                    .saturating_sub(lucene_store::codec_util::FOOTER_LENGTH);
                ranges.push(&bytes[tail..]);
            }
        }
        if !ranges.is_empty() {
            let _ = lucene_store::prefetch(&ranges);
        }
    }
}

/// The leading bytes of a postings file [`DirectoryReader::open_segments`]
/// prefetches for its header check: past any header (magic, codec name,
/// version, segment id and suffix), a page fetch covers the rest.
const POSTINGS_HEADER_PREFETCH: usize = 128;
