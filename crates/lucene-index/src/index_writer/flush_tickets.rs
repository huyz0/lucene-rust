//! A flush in three steps, for a caller that builds the segment while it
//! keeps adding documents: [`IndexWriter::take_flush`] freezes the buffer and
//! its deletes into a ticket and hands the documents out,
//! [`TakenFlush::build`] writes the segment's files with no borrow of the
//! writer, and [`IndexWriter::publish_flush`] joins the segment to the
//! writer's view in its ticket's order.
//!
//! This is [`IndexWriter::flush`] cut where Java's `DocumentsWriter` cuts it:
//! the ticket (`DocumentsWriterFlushQueue.addFlushTicket`) is taken with the
//! documents, the segment is built by `DocumentsWriterPerThread.flush`
//! outside `IndexWriter`'s monitor, and `publishFlushedSegment` pushes the
//! ticket's frozen packet, then the segment's own, then whatever was buffered
//! meanwhile. A delete or soft update issued between the take and the publish
//! is frozen after the segment takes its generation, so it reaches the taken
//! documents too.
//!
//! One flush is in flight at a time. While it is, nothing may freeze the
//! deletes buffered since the take (that packet would sort below the taken
//! segment and skip its documents) nor sweep unreferenced files (the build is
//! writing them): [`IndexWriter::flush`], commits, applying deletes and
//! [`IndexWriter::delete_unused_files`] answer [`Error::FlushInFlight`], and
//! automatic flushes and delete applications wait for the publish.
//!
//! The ticket itself is `DocumentsWriterFlushQueue`'s `FlushTicket`, which
//! [`IndexWriter::flush`] and the concurrent writer take the same way.

use std::sync::Arc;

use lucene_codecs::stored_fields::Document;
use lucene_store::Directory;

use super::{
    generate_segment_id, pending_postings::PendingPostings, to_segment_infos_version,
    DocumentBuffer, DocumentVector, Error, ExplicitDocs, ExplicitFields, IndexWriter,
    IndexingConfig, Result, SegmentTicket, DISABLE_AUTO_FLUSH, ID_LENGTH,
};
use crate::buffered_updates::FrozenBufferedUpdates;
use crate::created_outputs::CreatedOutputs;
use crate::segment_infos::SegmentCommitInfo;

/// A buffer [`IndexWriter::take_flush`] took: everything its segment is
/// built from, owned, so it can be built on another thread.
pub struct TakenFlush {
    ticket: SegmentTicket,
    cfg: Arc<IndexingConfig>,
    docs: Vec<Document>,
    custom_freq_terms: Vec<Vec<(String, i32)>>,
    vectors: Vec<Vec<DocumentVector>>,
    explicit: Vec<ExplicitFields>,
    postings: PendingPostings,
    has_blocks: bool,
    /// The index sort's `new_to_old`, which the publish hands the deletes.
    sort_map: Option<Vec<usize>>,
    /// Its inverse, which the build renumbers the postings by.
    old_to_new: Option<Vec<usize>>,
    /// The buffer's own deletes, in its insertion-order doc space.
    private: Option<FrozenBufferedUpdates>,
    ram_bytes: usize,
}

/// A taken flush whose segment is written, for [`IndexWriter::publish_flush`].
pub struct BuiltFlush {
    ticket: SegmentTicket,
    /// Every file the build wrote, deleted if the publish is refused.
    files: Vec<String>,
    sci: SegmentCommitInfo,
    si_files: Vec<String>,
    private: Option<FrozenBufferedUpdates>,
    sort_map: Option<Vec<usize>>,
}

/// A taken flush whose build failed: its documents are lost, so the caller
/// treats it as tragic. [`IndexWriter::abandon_flush`] still pushes what the
/// published segments owe and deletes the files the build made.
pub struct FailedFlush {
    ticket: SegmentTicket,
    files: Vec<String>,
    /// Why the build failed.
    pub error: Error,
}

impl std::fmt::Debug for TakenFlush {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TakenFlush")
            .field("segment", &self.ticket.segment_name)
            .field("docs", &self.docs.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for BuiltFlush {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuiltFlush")
            .field("segment", &self.ticket.segment_name)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for FailedFlush {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FailedFlush")
            .field("segment", &self.ticket.segment_name)
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

impl TakenFlush {
    /// The segment's name.
    pub fn segment_name(&self) -> &str {
        &self.ticket.segment_name
    }

    /// How many documents it holds.
    pub fn doc_count(&self) -> usize {
        self.docs.len()
    }

    /// The buffer's RAM when it was taken, which it holds until built.
    pub fn ram_bytes(&self) -> usize {
        self.ram_bytes
    }

    /// Writes the segment's files to `dir`, the directory the writer writes
    /// to (the same instance: a second one over the same files would not share
    /// its temporary names).
    ///
    /// # Errors
    ///
    /// The build failing, with what [`IndexWriter::abandon_flush`] needs.
    pub fn build(self, dir: &dyn Directory) -> std::result::Result<BuiltFlush, Box<FailedFlush>> {
        let created = CreatedOutputs::new(dir);
        let buffer = DocumentBuffer {
            docs: &self.docs,
            custom_freq_terms: &self.custom_freq_terms,
            vectors: &self.vectors,
            explicit: ExplicitDocs::Fields(&self.explicit),
            postings: Some(&self.postings),
            beside: None,
            old_to_new: self.old_to_new.as_deref(),
            has_blocks: self.has_blocks,
            stored: None,
            limit: None,
            partition: None,
            graphs: &[],
        };
        let written = self.cfg.build_and_write_segment(
            &created,
            &buffer,
            &self.ticket.segment_name,
            self.ticket.segment_id,
            None,
        );
        match written {
            Ok((sci, si_files)) => Ok(BuiltFlush {
                ticket: self.ticket,
                // ALLOC: the segment's file names, once a build.
                files: created.files().iter().cloned().collect(),
                sci,
                si_files,
                private: self.private,
                sort_map: self.sort_map,
            }),
            Err(error) => {
                // ALLOC: the failed build's file names, once.
                let files = created.files().iter().cloned().collect();
                // ALLOC: one box, on a failed build only.
                Err(Box::new(FailedFlush {
                    ticket: self.ticket,
                    files,
                    error,
                }))
            }
        }
    }
}

impl IndexWriter<'_> {
    /// Whether a buffer past its flush thresholds waits for
    /// [`Self::take_flush`] instead of flushing inside the add that crossed
    /// them; [`Self::flush_wanted`] then says one is due. With no flush in
    /// flight, a deferring writer's buffer still flushes in the add once it
    /// holds twice the RAM buffer, or past the per-buffer hard limit
    /// (`hardMaxBytesPerDWPT`), so a caller that never takes holds no more. While one
    /// is, nothing stalls the adds as Java's stall control would: the
    /// caller bounds the buffer, publishing before it takes more. Off by
    /// default.
    pub fn set_defer_flush(&mut self, defer: bool) {
        self.defer_flush = defer;
    }

    /// Whether the buffer crossed a flush threshold while flushes were
    /// deferred or one was in flight.
    pub fn flush_wanted(&self) -> bool {
        self.flush_wanted
    }

    /// Whether documents are buffered or a taken flush still holds some:
    /// either is a change no reader or commit has yet.
    pub(super) fn buffered_or_in_flight(&self) -> bool {
        self.buffered_docs() > 0 || self.in_flight.is_some()
    }

    /// Whether a deferring writer's buffer is past twice its RAM buffer, or
    /// past the per-buffer hard limit: a caller that never takes the flush
    /// still holds no more than that.
    pub(super) fn deferred_past_cap(&self) -> bool {
        let active = self.buffered_ram_bytes();
        active > crate::concurrent_writer::HARD_MAX_BYTES_PER_SLOT
            || self
                .ram_buffer_bytes()
                .is_some_and(|limit| active >= limit.saturating_mul(2))
    }

    /// Whether a taken flush is not yet published or abandoned.
    pub fn flush_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    /// The buffer bytes a taken flush holds until it is published or
    /// abandoned (`DocumentsWriterFlushControl.flushBytes`), which
    /// [`Self::ram_bytes_used`] counts with the buffer, as Java's
    /// `ramBytesUsed` does.
    pub fn flushing_bytes(&self) -> usize {
        self.in_flight.as_ref().map_or(0, |(_, bytes)| *bytes)
    }

    /// The buffer and the flush in flight (`DocumentsWriter.ramBytesUsed`).
    pub(super) fn held_ram_bytes(&self) -> usize {
        self.buffered_ram_bytes()
            .saturating_add(self.flushing_bytes())
    }

    /// `DocumentsWriterFlushControl.updateStallState`: whether adds should
    /// wait for the flush in flight, because it and the buffer filled since
    /// pass twice the RAM buffer (`stallLimitBytes`). Java blocks the adding
    /// threads on it; this writer is the caller's to borrow, so the caller
    /// waits until it publishes. Java also leaves the stall once the active
    /// buffer alone passes the limit, because another flush thread then
    /// checks that buffer out; here only one flush is in flight at a time,
    /// so the stall holds until it publishes, or memory would not be bounded.
    pub fn flush_stalled(&self) -> bool {
        let Some(limit) = self.ram_buffer_bytes().map(|b| b.saturating_mul(2)) else {
            return false;
        };
        let flushing = self.flushing_bytes();
        flushing > 0 && self.buffered_ram_bytes().saturating_add(flushing) > limit
    }

    fn is_in_flight(&self, segment: &str) -> bool {
        self.in_flight
            .as_ref()
            .is_some_and(|(name, _)| name == segment)
    }

    /// Takes the buffered documents and their deletes for a segment built
    /// with [`TakenFlush::build`]; adds go on into an empty buffer. `None`
    /// when nothing is buffered, or when the buffer is partitioned
    /// ([`Self::set_segment_partitioning`]), which only [`Self::flush`]
    /// writes. The build reads the configuration as of the take: a field
    /// registered later is not in it, as a Java flush reads its own field
    /// infos.
    ///
    /// # Errors
    ///
    /// A flush already in flight, a prepared commit, a lost write lock, or
    /// the buffer refused as [`Self::flush`] refuses it (documents unchanged).
    pub fn take_flush(&mut self) -> Result<Option<TakenFlush>> {
        if self.in_flight.is_some() {
            return Err(Error::FlushInFlight("take_flush"));
        }
        if self.prepared_commit.is_some() {
            return Err(Error::PreparedCommitPending("take_flush"));
        }
        if !self.parked.is_empty() || self.pending_partition.is_some() {
            return Ok(None);
        }
        self.write_pending_try_changes()?;
        self.ensure_write_lock_valid()?;
        if self.pending_docs.is_empty() {
            return Ok(None);
        }
        self.validate_configured_term_vector_schema()?;
        self.release_nrt_holds()?;
        // As `flush`: sorted before the ticket, so a refusal leaves the
        // writer as it was.
        let sort_map = self.sort_pending_buffer()?;
        let ticket = self.begin_segment(None);
        let old_to_new = sort_map.as_ref().map(|new_to_old| {
            // ALLOC: one entry a taken document, under an index sort only.
            let mut old_to_new = vec![0usize; new_to_old.len()];
            for (new, &old) in new_to_old.iter().enumerate() {
                old_to_new[old] = new;
            }
            old_to_new
        });
        let private = self
            .delete_queue
            .freeze_private_buffer(&ticket.segment_name);
        let taken = TakenFlush {
            cfg: Arc::clone(&self.cfg),
            docs: std::mem::take(&mut self.pending_docs),
            custom_freq_terms: std::mem::take(&mut self.pending_custom_freq_terms),
            vectors: std::mem::take(&mut self.pending_vectors),
            explicit: std::mem::take(&mut self.pending_explicit),
            postings: std::mem::take(&mut self.pending_postings),
            has_blocks: std::mem::replace(&mut self.pending_has_blocks, false),
            sort_map,
            old_to_new,
            private,
            ram_bytes: std::mem::replace(&mut self.ram_bytes_used, 0),
            ticket,
        };
        // ALLOC: the segment's name, once a take.
        self.in_flight = Some((taken.ticket.segment_name.clone(), taken.ram_bytes));
        self.flush_wanted = false;
        Ok(Some(taken))
    }

    /// Joins a built segment to this writer's view, then applies its deletes
    /// and every delete buffered since its take, as [`Self::flush`] ends.
    ///
    /// # Errors
    ///
    /// `built` not being the flush in flight (taken before a rollback, or
    /// by another writer), whose files the caller then deletes; or the
    /// publish failing as [`Self::flush`]'s does.
    pub fn publish_flush(&mut self, built: BuiltFlush) -> Result<()> {
        if !self.is_in_flight(&built.ticket.segment_name) {
            // Cleanup errors must not replace the refusal.
            let _ = self.deleter.delete_new_files(&built.files);
            return Err(Error::FlushInFlight("publish_flush of another flush"));
        }
        self.in_flight = None;
        drop(built.files);
        self.publish_segment(
            built.ticket,
            built.sci,
            built.si_files,
            built.private,
            built.sort_map,
        )
    }

    /// Gives up a flush whose build failed: what the published segments
    /// owed at its take still joins the stream, and the files the build made
    /// are deleted. The taken documents are lost and the writer cannot tell:
    /// the caller treats this as tragic (closes the writer, or rolls it back
    /// and replays its own log). Returns the build's error.
    pub fn abandon_flush(&mut self, failed: Box<FailedFlush>) -> Error {
        let failed = *failed;
        if self.is_in_flight(&failed.ticket.segment_name) {
            self.in_flight = None;
            self.abandon_segment(failed.ticket);
        }
        // Cleanup errors must not replace the build's.
        let _ = self.deleter.delete_new_files(&failed.files);
        failed.error
    }
}

impl IndexWriter<'_> {
    /// Whether [`Self::maybe_flush`] would flush or apply deletes now.
    pub(super) fn over_flush_thresholds(&self) -> bool {
        if self.max_buffered_docs != DISABLE_AUTO_FLUSH
            && self.buffered_docs() >= self.max_buffered_docs as usize
        {
            return true;
        }
        let active = self.buffered_ram_bytes();
        self.ram_buffer_bytes().is_some_and(|limit| {
            active.saturating_add(self.delete_queue.global_ram_bytes()) >= limit
        }) || active > crate::concurrent_writer::HARD_MAX_BYTES_PER_SLOT
    }

    /// The first half of a flush, `DocumentsWriter.doFlush`'s
    /// `FlushTicket`: freeze what the **already written** segments owe as of
    /// now, and claim the new segment's name and id.
    ///
    /// The frozen packet is *carried*, not pushed: `publish_segment` pushes it
    /// immediately before the segment's own packet, in ticket order. Java's
    /// `publishFlushedSegment` does exactly that, and it is what keeps
    /// generations honest when builds overlap: a delete issued after this
    /// segment's documents were taken but before its publish is frozen by a
    /// *later* ticket, so it gets a higher generation than this segment and
    /// applies to it. Pushed here instead, it would sort below this segment
    /// and skip it.
    ///
    /// `reserved` is a name and id [`Self::reserve_segment`] handed out
    /// earlier, for a buffer that started writing its segment's files.
    pub(crate) fn begin_segment(
        &mut self,
        reserved: Option<&(String, [u8; ID_LENGTH])>,
    ) -> SegmentTicket {
        let global = self.delete_queue.freeze_global_buffer();
        let (segment_name, segment_id) = match reserved {
            Some((name, id)) => (name.clone(), *id),
            None => self.reserve_segment(),
        };
        SegmentTicket {
            segment_name,
            segment_id,
            global,
        }
    }

    /// A new segment's name and id, taken now for a segment written later.
    pub(crate) fn reserve_segment(&mut self) -> (String, [u8; ID_LENGTH]) {
        let segment_name = self.new_segment_name();
        let segment_id = generate_segment_id(self.segment_infos.counter);
        (segment_name, segment_id)
    }

    /// Pins files a buffer writes before its segment exists against the
    /// deleter's sweeps, until [`Self::release_files`].
    pub(crate) fn hold_new_files(&mut self, files: &[String]) {
        self.deleter.hold_files(files);
    }

    /// A ticket whose segment could not be built: its frozen packet still
    /// joins the stream, since the segments already written owe it regardless.
    pub(crate) fn abandon_segment(&mut self, ticket: SegmentTicket) {
        if let Some(global) = ticket.global {
            self.updates_stream.push(global);
        }
    }

    /// The last half of a flush, `IndexWriter.publishFlushedSegment`: the
    /// segment just written joins this writer's view, its own deletes
    /// (`private`, each still carrying the buffer position it was issued at,
    /// in the pre-sort doc space `sort_map` translates) are resolved against
    /// it, and every other pending packet is applied.
    pub(crate) fn publish_segment(
        &mut self,
        ticket: SegmentTicket,
        sci: SegmentCommitInfo,
        si_files: Vec<String>,
        private: Option<crate::buffered_updates::FrozenBufferedUpdates>,
        sort_map: Option<Vec<usize>>,
    ) -> Result<()> {
        self.publish_segment_with(ticket, sci, si_files, private, sort_map, true)
    }

    /// [`Self::publish_segment`], with the choice of whether the deletes
    /// buffered *since* the ticket are frozen and applied too.
    /// [`IndexWriter::flush`] does (`true`): nothing is in flight, so this is
    /// Java's `applyAllDeletes`. A
    /// [`crate::concurrent_writer::ConcurrentIndexWriter`] must not (`false`)
    /// while another segment is still being built: those deletes are owed to
    /// that segment too, and only a packet pushed after its own ticket can
    /// reach it -- freezing them now would apply them to every published
    /// segment and drop them before the in-flight one exists. Java routes
    /// every such freeze through its ticket queue for the same reason.
    pub(crate) fn publish_segment_with(
        &mut self,
        ticket: SegmentTicket,
        sci: SegmentCommitInfo,
        si_files: Vec<String>,
        private: Option<crate::buffered_updates::FrozenBufferedUpdates>,
        sort_map: Option<Vec<usize>>,
        freeze_global: bool,
    ) -> Result<()> {
        let segment_name = sci.segment_name.clone();
        debug_assert_eq!(segment_name, ticket.segment_name);
        // `publishFrozenUpdates` before `publishFlushedSegment`: the packet the
        // ticket froze takes the lower generation.
        if let Some(global) = ticket.global {
            self.updates_stream.push(global);
        }
        // `IndexWriter.publishFlushedSegment`: `rld.sortMap = sortMap`. See
        // [`Self::pending_sort_map`] for why this port scopes it to this call
        // rather than pooling a reader for the writer's lifetime.
        if let Some(m) = sort_map {
            self.pending_sort_map
                .retain(|(name, _)| name != &segment_name);
            self.pending_sort_map.push((segment_name.clone(), m));
        }

        // `IndexWriter.publishFlushedSegment`: the segment-private packet
        // (this segment's own deletes, each still carrying the buffer position
        // it was issued at) is pushed, and the generation it receives becomes
        // the segment's `bufferedDeletesGen`. With no private packet, Java
        // burns a generation anyway (`bufferedUpdatesStream.getNextGen()`), so
        // that every packet pushed *before* this flush sorts strictly below
        // the new segment and therefore cannot touch it.
        let mut sci = sci;
        let gen = match private {
            Some(packet) => self.updates_stream.push(packet),
            None => self.updates_stream.next_gen(),
        };
        sci.set_buffered_deletes_gen(gen);
        // `SegmentCommitInfo` holding its `SegmentInfo` is what lets Java's
        // `SegmentInfos.files()` -- and therefore every `IndexFileDeleter`
        // checkpoint -- read a segment's file set out of memory. This port's
        // `SegmentCommitInfo` deliberately does not own the parsed `.si`, so
        // the list is handed over explicitly here, from the same in-memory
        // `SegmentInfo` `seal_flushed_segment` just encoded.
        self.deleter.record_segment_files(&sci, &si_files);
        // Its `.si` carries this writer's version; recorded here for the same
        // reason, so no commit ever reads it back.
        self.segment_versions.insert(
            sci.segment_name.clone(),
            to_segment_infos_version(self.cfg.lucene_version),
        );
        self.flushed_segments.push(sci);

        // `IndexFileDeleter.checkpoint(segmentInfos, false)`: the new segment's
        // files are now referenced by this writer's in-memory view, so nothing
        // reclaims them before a commit names them.
        let live = self.live_infos();
        self.deleter.checkpoint(&live, false)?;

        // Only now that the segment and the packets are in: a failure here
        // must not lose documents and deletes already acknowledged.
        self.write_pending_try_changes()?;
        if freeze_global {
            self.apply_all_deletes_and_updates()?;
        } else {
            self.apply_stream_packets()?;
        }
        // Every packet with a limit below `MAX_DOC_ID_UPTO` for this segment
        // was applied above (`apply_all_deletes_and_updates` drains the whole
        // stream), so the map has no further reader.
        self.pending_sort_map.clear();

        let live = self.live_infos();
        self.deleter.checkpoint(&live, false)?;
        Ok(())
    }
}
