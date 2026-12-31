//! `IndexWriter.maybeMerge()`, `flushNextBuffer()`, `close()` under
//! `IndexWriterConfig.setCommitOnClose`, and `LiveIndexWriterConfig
//! .setMergedSegmentWarmer`, and [`MergeReport`], what a
//! [`super::MergeListener`] hears about each merge.

use std::sync::Arc;

use super::{Error, IndexWriter, MergeEvent, MergeListener, MergeTimes, Result};
use crate::segment_infos::SegmentCommitInfo;
use lucene_store::directory::Directory;

/// `IndexWriter.IndexReaderWarmer`: called with every newly merged segment
/// after its files are written and before the merge is published, so a
/// near-real-time reader opened next finds it warm. Java hands it the merged
/// segment's `LeafReader`; the reader lives above this crate, so a warmer
/// here gets the directory and the segment, and opens what it wants to warm.
pub trait MergedSegmentWarmer: Send + Sync {
    /// `warm(reader)`. A failure fails the merge, as in Java.
    fn warm(&self, dir: &dyn Directory, segment: &SegmentCommitInfo) -> Result<()>;
}

impl IndexWriter<'_> {
    /// `IndexWriter.maybeMerge()`: runs the merges the merge policy wants now,
    /// one after another on this thread (this writer's scheduler is serial;
    /// a [`crate::concurrent_writer::ConcurrentIndexWriter`] takes any
    /// [`crate::merge_scheduler::MergeScheduler`]). Merged segments are
    /// published in this writer's view only, as `commitMerge` publishes
    /// them, and become durable with the next commit. A no-op without a
    /// merge policy.
    pub fn maybe_merge(&mut self) -> Result<()> {
        self.run_serial_merge(|w| w.auto_merge(crate::merge_policy::MergeTrigger::Explicit))
    }

    /// Runs the built-in tiered policy's serial merges under caller admission.
    ///
    /// `admit` receives the selected group's full physical input bytes and
    /// max document count, including deletions. The guard stays alive until that
    /// merge finishes. Returning `None` leaves the inputs eligible for a later
    /// call. The policy reselects from current segments after a round of merges.
    ///
    /// # Errors
    /// Propagates the failures of [`Self::maybe_merge`]. A pluggable merge
    /// policy is refused because it may supply custom merge sources. A file
    /// length that cannot be verified stops the round before admission.
    pub fn maybe_merge_with_admission<G>(
        &mut self,
        mut admit: impl FnMut(u64, u64) -> Option<G>,
    ) -> Result<()> {
        if self.pluggable_merge_policy.is_some() {
            return Err(Error::MergeAdmissionPolicy);
        }
        self.run_serial_merge(|writer| {
            writer.auto_merge_tiered(|writer, group| {
                let (bytes, docs) = writer.admitted_merge_size(group)?;
                Ok(admit(bytes, docs))
            })
        })
    }

    fn run_serial_merge(&mut self, run: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        self.write_pending_try_changes()?;
        if self.merge_policy.is_none() && self.pluggable_merge_policy.is_none() {
            return Ok(());
        }
        if self.prepared_commit.is_some() {
            return Err(Error::PreparedCommitPending("maybe_merge"));
        }
        if self.taken_merge.is_some() {
            return Err(Error::MergeInFlight("maybe_merge"));
        }
        let by_caller = std::mem::replace(&mut self.merges_by_caller, true);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(self)));
        self.merges_by_caller = by_caller;
        match result {
            Ok(merged) => merged,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    pub(super) fn auto_merge_tiered<G>(
        &mut self,
        mut admit: impl FnMut(&Self, &[String]) -> Result<Option<G>>,
    ) -> Result<()> {
        let config = self
            .merge_policy
            .clone()
            .expect("auto_merge only called when merge_policy is Some");
        loop {
            let stats = self.segment_stats()?;
            let groups =
                self.per_partition_stats(&stats, |s| crate::merge_policy::find_merges(s, &config))?;
            let mut executed = false;
            for group in groups {
                let Some(_held) = admit(self, &group)? else {
                    continue;
                };
                self.execute_merge(&group)?;
                executed = true;
            }
            if !executed {
                return Ok(());
            }
        }
    }

    pub(super) fn admitted_merge_size(&self, group: &[String]) -> Result<(u64, u64)> {
        use crate::index_file_deleter::IndexFileDeleter;

        let mut bytes = 0u64;
        let mut docs = 0u64;
        for commit in &self.segment_infos.segments {
            if !group.contains(&commit.segment_name) {
                continue;
            }
            let info = self.cfg.reader_pool.segment_info(self.dir, commit)?;
            docs = docs.saturating_add(u64::try_from(info.doc_count).unwrap_or(0));
            let files = IndexFileDeleter::with_self_listing(
                &commit.segment_name,
                commit.files(&info.files),
            );
            for file in files {
                bytes = bytes.saturating_add(self.dir.file_length(&file)?);
            }
        }
        Ok((bytes, docs))
    }

    /// `IndexWriter.flushNextBuffer()`: flushes the buffered documents into a
    /// segment (without committing), returning whether there were any. This
    /// writer has one buffer; a [`crate::concurrent_writer::ConcurrentIndexWriter`]
    /// flushes its largest.
    pub fn flush_next_buffer(&mut self) -> Result<bool> {
        self.write_pending_try_changes()?;
        if self.pending_docs.is_empty() {
            return Ok(false);
        }
        self.flush()?;
        Ok(true)
    }

    /// `IndexWriterConfig.setCommitOnClose(on)`: whether [`Self::close`]
    /// commits (`true`, Java's default) or rolls back.
    pub fn set_commit_on_close(&mut self, on: bool) {
        self.commit_on_close = on;
    }

    /// `getCommitOnClose()`.
    pub fn commit_on_close(&self) -> bool {
        self.commit_on_close
    }

    /// `IndexWriter.close()`: commits everything (running the merges a
    /// commit runs) when [`Self::commit_on_close`], else discards everything
    /// since the last commit (`rollback`); then releases the write lock.
    /// Dropping a writer without `close` is a rollback that keeps no files
    /// it wrote (the next writer's deleter reclaims them), as a crashed
    /// Java writer's are.
    ///
    /// # Errors
    /// [`Error::PreparedCommitPending`] when a prepared commit was neither
    /// finished nor rolled back: whoever prepared it has not decided yet, so
    /// closing does not publish it.
    pub fn close(mut self) -> Result<()> {
        // A taken merge cannot be published into a closed writer.
        self.cancel_taken_merge();
        if self.commit_on_close {
            if self.prepared_commit.is_some() {
                return Err(Error::PreparedCommitPending("close"));
            }
            self.commit()?;
        } else {
            self.try_rollback()?;
        }
        Ok(())
    }

    /// `LiveIndexWriterConfig.setMergedSegmentWarmer(warmer)`: see
    /// [`MergedSegmentWarmer`]. `None` (the default) warms nothing.
    pub fn set_merged_segment_warmer(&mut self, warmer: Option<Arc<dyn MergedSegmentWarmer>>) {
        self.cfg_mut().merged_segment_warmer = warmer;
    }
}

#[cfg(test)]
mod tests;

/// One merge as its [`MergeListener`] hears it
/// (`OpenSearchConcurrentMergeScheduler.doMerge`): `before_merge` when
/// started, `after_merge` when finished -- with its pause times when it ran
/// under a rate limiter -- and, should the merge unwind instead, `after_merge`
/// as failed, so the listener never keeps a merge that ended.
pub(crate) struct MergeReport {
    listened: Option<(std::sync::Arc<dyn MergeListener>, MergeEvent)>,
    progress: Option<std::sync::Arc<crate::merge_rate_limiter::OneMergeProgress>>,
    started: std::time::Instant,
}

impl MergeReport {
    pub(crate) fn start(
        listened: Option<(std::sync::Arc<dyn MergeListener>, MergeEvent)>,
        progress: Option<std::sync::Arc<crate::merge_rate_limiter::OneMergeProgress>>,
    ) -> Self {
        if let Some((listener, event)) = &listened {
            listener.before_merge(event);
        }
        MergeReport {
            listened,
            progress,
            started: std::time::Instant::now(),
        }
    }

    /// The merge ended with `result`; an aborted merge is not a failure
    /// (`MergeAbortedException`).
    pub(crate) fn finish<T>(mut self, result: &Result<T>) {
        let failure = result
            .as_ref()
            .err()
            .filter(|e| !matches!(e, Error::MergeAborted));
        self.send(failure);
    }

    fn send(&mut self, failure: Option<&Error>) {
        let Some((listener, event)) = self.listened.take() else {
            return;
        };
        let ms = |ns: u64| ns / 1_000_000;
        let (stopped_ms, throttled_ms) = self.progress.as_ref().map_or((0, 0), |p| {
            (
                ms(p.pause_time_ns(crate::merge_rate_limiter::PauseReason::Stopped)),
                ms(p.pause_time_ns(crate::merge_rate_limiter::PauseReason::Paused)),
            )
        });
        let times = MergeTimes {
            took_ms: u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            stopped_ms,
            throttled_ms,
        };
        listener.after_merge(&event, times, failure);
    }
}

impl Drop for MergeReport {
    fn drop(&mut self) {
        if self.listened.is_some() {
            self.send(Some(&Error::MergeThreadPanicked(
                "a merge panicked".to_string(),
            )));
        }
    }
}
