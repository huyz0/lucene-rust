//! A merge taken out of the writer, run without it, and published back:
//! `IndexWriter.mergeInit` ([`IndexWriter::take_merge`]), `mergeMiddle` on
//! the caller's thread ([`TakenMerge::run`]) and `commitMerge`
//! ([`IndexWriter::publish_merge`]), so a caller that guards the writer with
//! a lock holds it only to take and to publish.
//!
//! Every taken merge ends in a publish, an abandon or
//! [`IndexWriter::cancel_merge`]. Java's `rollback` and `close` wait for
//! running merges; here the caller joins the thread running a taken merge
//! before it drops the writer or opens another on the same directory, which
//! would reuse the merged segment's name.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use super::{Error, IndexWriter, IndexingConfig, MergeOutcome, MergePlan, MergeReport, Result};
use crate::created_outputs::CreatedOutputs;
use crate::merge_policy::{find_merges, MergePolicyConfig};
use crate::merge_rate_limiter::{MergeDirectory, MergeRateLimiter, OneMergeProgress};
use lucene_store::directory::Directory;

/// Numbers each writer that takes a merge, so a merge one writer took is
/// never mistaken for another's.
static NEXT_WRITER: AtomicU64 = AtomicU64::new(1);

/// Which writer took a merge, and which of its merges it was.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Token {
    writer: u64,
    merge: u64,
}

/// The writer's taken merges: the one in flight, and how to tell its own.
#[derive(Default)]
pub(super) struct TakenMerges {
    /// This writer's number, drawn at its first take.
    writer: u64,
    /// Merges taken so far.
    taken: u64,
    current: Option<InFlightMerge>,
}

impl TakenMerges {
    /// The segment the merge in flight writes, whose files a sweep keeps.
    pub(super) fn merged_name(&self) -> Option<&str> {
        self.current.as_ref().map(|m| m.merged_name.as_str())
    }

    fn next(&mut self) -> Token {
        if self.writer == 0 {
            self.writer = NEXT_WRITER.fetch_add(1, Ordering::Relaxed);
        }
        self.taken = self.taken.saturating_add(1);
        Token {
            writer: self.writer,
            merge: self.taken,
        }
    }

    /// Whether `token` is a merge of this writer's: its files are its own.
    fn took(&self, token: Token) -> bool {
        token.writer == self.writer
    }
}

/// The writer's record of its taken merge.
struct InFlightMerge {
    token: Token,
    merged_name: String,
    names: Vec<String>,
    held: Vec<String>,
    progress: Arc<OneMergeProgress>,
}

/// Stops a taken merge from another thread: its next write fails.
#[derive(Clone)]
pub struct MergeAbort(Arc<OneMergeProgress>);

impl MergeAbort {
    /// Aborts the merge; [`TakenMerge::run`] then fails with
    /// [`Error::MergeAborted`].
    pub fn abort(&self) {
        self.0.abort();
    }

    /// Whether the merge was aborted, by this handle or by the writer.
    pub fn is_aborted(&self) -> bool {
        self.0.is_aborted()
    }
}

/// A merge [`IndexWriter::take_merge`] took: its sources and the merged
/// segment's name, ready to [`Self::run`] without the writer.
#[must_use = "a taken merge is published, abandoned or cancelled, or the writer merges nothing more"]
pub struct TakenMerge {
    cfg: Arc<IndexingConfig>,
    plan: MergePlan,
    progress: Arc<OneMergeProgress>,
    token: Token,
    report: MergeReport,
}

/// A merge that ran: publish it with [`IndexWriter::publish_merge`].
#[must_use = "a merge that ran is published or cancelled, or the writer merges nothing more"]
pub struct RanMerge {
    plan: MergePlan,
    outcome: MergeOutcome,
    files: Vec<String>,
    token: Token,
    report: MergeReport,
}

/// A merge that failed, was aborted or panicked: give it back with
/// [`IndexWriter::abandon_merge`], which deletes what it wrote.
#[must_use = "a failed merge is abandoned, or the writer merges nothing more"]
pub struct FailedMerge {
    plan: MergePlan,
    files: Vec<String>,
    token: Token,
    report: MergeReport,
    error: Error,
}

impl TakenMerge {
    /// The segments this merge reads.
    pub fn sources(&self) -> &[String] {
        &self.plan.names
    }

    /// The segment this merge writes.
    pub fn merged_segment(&self) -> &str {
        &self.plan.merged_name
    }

    /// A handle that aborts this merge.
    pub fn abort_handle(&self) -> MergeAbort {
        MergeAbort(Arc::clone(&self.progress))
    }

    /// Writes the merged segment into `dir` without the writer. `dir` is the
    /// writer's own directory: the merge reads its sources there, and the
    /// writer publishes what it finds there. Every output checks for an abort as it writes, so an
    /// aborted merge stops at its next write. A panic is caught and returned
    /// as [`Error::MergeThreadPanicked`], so what the merge wrote is still
    /// deleted when it is abandoned.
    pub fn run(self, dir: &dyn Directory) -> std::result::Result<RanMerge, Box<FailedMerge>> {
        let limiter = Arc::new(MergeRateLimiter::new(Arc::clone(&self.progress)));
        let aborting = MergeDirectory::new(dir, limiter);
        let tracking = CreatedOutputs::new(&aborting);
        let ran = catch_unwind(AssertUnwindSafe(|| {
            self.cfg
                .run_merge_with_progress(&tracking, &self.plan, &self.progress)
        }));
        let files: Vec<String> = tracking.files().iter().cloned().collect();
        let error = match ran {
            Ok(Ok(outcome)) => {
                return Ok(RanMerge {
                    plan: self.plan,
                    outcome,
                    files,
                    token: self.token,
                    report: self.report,
                });
            }
            Ok(Err(_)) if self.progress.is_aborted() => Error::MergeAborted,
            Ok(Err(e)) => e,
            Err(panic) => Error::MergeThreadPanicked(panic_message(panic.as_ref())),
        };
        Err(Box::new(FailedMerge {
            plan: self.plan,
            files,
            token: self.token,
            report: self.report,
            error,
        }))
    }
}

impl RanMerge {
    /// Deletes what the merge wrote, for a merge whose writer is gone: it
    /// can no longer be published. Call it before another writer opens the
    /// directory, which may reuse the merged segment's name.
    pub fn discard(self, dir: &dyn Directory) {
        discard(dir, &self.files);
    }
}

impl FailedMerge {
    /// Why the merge failed.
    pub fn error(&self) -> &Error {
        &self.error
    }

    /// [`RanMerge::discard`] for a failed merge.
    pub fn discard(self, dir: &dyn Directory) {
        discard(dir, &self.files);
    }
}

fn discard(dir: &dyn Directory, files: &[String]) {
    for file in files {
        // Best effort: a file left behind is reclaimed by the next sweep.
        let _ = dir.delete_file(file);
    }
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a merge panicked".to_string())
}

impl IndexWriter<'_> {
    /// Takes the first merge `policy` proposes over the current segments, to
    /// [`TakenMerge::run`] without this writer; `None` when none is due.
    /// One merge is in flight at a time. While it is, its sources stay in
    /// this writer: documents may be added, deleted and updated, flushed and
    /// committed, and the deletes and doc-value updates that reach the
    /// sources are carried onto the merged segment when it is published.
    /// The writer's own merges ([`Self::maybe_merge`], merges on commit,
    /// [`Self::force_merge`]) wait for it.
    ///
    /// # Errors
    ///
    /// A merge already in flight, a prepared commit, a pluggable merge
    /// policy, a lost write lock, or segment sizes that cannot be read.
    pub fn take_merge(&mut self, policy: &MergePolicyConfig) -> Result<Option<TakenMerge>> {
        Ok(self
            .take_merge_with_admission(policy, |_, _| Some(()))?
            .map(|(taken, ())| taken))
    }

    /// [`Self::take_merge`], under caller admission: `admit` receives each
    /// proposed group's physical input bytes and max document count and
    /// returns a guard to keep while the merge runs, or `None` to try the
    /// next group.
    ///
    /// # Errors
    ///
    /// As [`Self::take_merge`].
    pub fn take_merge_with_admission<G>(
        &mut self,
        policy: &MergePolicyConfig,
        mut admit: impl FnMut(u64, u64) -> Option<G>,
    ) -> Result<Option<(TakenMerge, G)>> {
        self.write_pending_try_changes()?;
        if self.merge_in_flight() {
            return Err(Error::MergeInFlight("take_merge"));
        }
        if self.prepared_commit.is_some() {
            return Err(Error::PreparedCommitPending("take_merge"));
        }
        if self.pluggable_merge_policy.is_some() {
            return Err(Error::MergeAdmissionPolicy);
        }
        self.ensure_write_lock_valid()?;
        let stats = self.segment_stats()?;
        let groups = self.per_partition_stats(&stats, |s| find_merges(s, policy))?;
        for group in groups {
            let (bytes, docs) = self.admitted_merge_size(&group)?;
            let Some(guard) = admit(bytes, docs) else {
                continue;
            };
            // The compound file is built by the run, off the writer, as
            // `mergeMiddle` builds it, not by the publish.
            let compound = self.compound_file_decider()?;
            let mut plan = self.begin_merge(&group)?;
            if plan.early_compound.is_none() {
                plan.early_compound = Some(compound);
            }
            let progress = Arc::new(OneMergeProgress::new());
            let report = MergeReport::start(self.merge_event(&plan), Some(Arc::clone(&progress)));
            let token = self.taken_merge.next();
            self.taken_merge.current = Some(InFlightMerge {
                token,
                merged_name: plan.merged_name.clone(),
                names: plan.names.clone(),
                held: plan.held.clone(),
                progress: Arc::clone(&progress),
            });
            let taken = TakenMerge {
                cfg: Arc::clone(&self.cfg),
                plan,
                progress,
                token,
                report,
            };
            return Ok(Some((taken, guard)));
        }
        Ok(None)
    }

    /// Whether a taken merge is not yet published, abandoned or cancelled.
    pub fn merge_in_flight(&self) -> bool {
        self.taken_merge.current.is_some()
    }

    /// Puts a merged segment in place of its sources in this writer's view,
    /// with the deletes and doc-value updates the sources took while it ran,
    /// as [`Self::maybe_merge`] publishes one; the next commit makes it
    /// durable. Returns `false` when a source left the index while the merge
    /// ran (a [`Self::delete_all`], or all its documents deleted): the merge
    /// is dropped and its files deleted.
    ///
    /// # Errors
    ///
    /// [`Error::MergeAborted`] when `ran` is not the merge in flight: taken
    /// before a rollback, a `delete_all` or [`Self::cancel_merge`], whose
    /// files are deleted, or by another writer, whose files are left to
    /// [`RanMerge::discard`]. [`Error::PreparedCommitPending`] while a
    /// commit is prepared, where Java publishes into the in-memory infos:
    /// its files are deleted. Otherwise the publish failing as
    /// [`Self::maybe_merge`]'s does.
    pub fn publish_merge(&mut self, ran: RanMerge) -> Result<bool> {
        let RanMerge {
            plan,
            outcome,
            files,
            token,
            report,
        } = ran;
        if !self.is_taken(token) {
            if self.taken_merge.took(token) {
                // Cleanup errors must not replace the refusal.
                let _ = self.deleter.delete_new_files(&files);
            }
            let refused = Err(Error::MergeAborted);
            report.finish(&refused);
            return refused;
        }
        if self.prepared_commit.is_some() {
            self.taken_merge.current = None;
            let _ = self.abort_merge(plan);
            let _ = self.deleter.delete_new_files(&files);
            let refused = Err(Error::PreparedCommitPending("publish_merge"));
            report.finish(&refused);
            return refused;
        }
        self.taken_merge.current = None;
        let by_caller = std::mem::replace(&mut self.merges_by_caller, true);
        let published = self.finish_merge(plan, outcome);
        self.merges_by_caller = by_caller;
        if published.is_err() {
            let _ = self.deleter.delete_new_files(&files);
        }
        report.finish(&published);
        published
    }

    /// Gives back a merge whose run failed: its sources are released and the
    /// files it wrote deleted (another writer's merge is left to
    /// [`FailedMerge::discard`]). Returns the run's error.
    pub fn abandon_merge(&mut self, failed: Box<FailedMerge>) -> Error {
        let FailedMerge {
            plan,
            files,
            token,
            report,
            error,
        } = *failed;
        if self.is_taken(token) {
            self.taken_merge.current = None;
            // Cleanup errors must not replace the run's.
            let _ = self.abort_merge(plan);
        }
        if self.taken_merge.took(token) {
            let _ = self.deleter.delete_new_files(&files);
        }
        let failed = Err::<(), _>(error);
        report.finish(&failed);
        failed.err().unwrap_or(Error::MergeAborted)
    }

    fn is_taken(&self, token: Token) -> bool {
        self.taken_merge
            .current
            .as_ref()
            .is_some_and(|m| m.token == token)
    }

    /// Aborts the taken merge and releases its sources, for a caller that
    /// lost it (its thread gone before it published or abandoned it). Its
    /// publish or abandon, should it still come, only deletes what it wrote.
    /// The run may still be reading the sources: on a directory that cannot
    /// delete an open file it fails, and is abandoned.
    pub fn cancel_merge(&mut self) {
        self.cancel_taken_merge();
    }

    /// [`Self::cancel_merge`]: a rollback, a `delete_all` or a close makes
    /// the taken merge's publish moot.
    pub(super) fn cancel_taken_merge(&mut self) {
        let Some(merge) = self.taken_merge.current.take() else {
            return;
        };
        merge.progress.abort();
        self.cfg.merging_updates.stop(&merge.names);
        // A file left held is only kept until the writer closes.
        let _ = self.deleter.release_files(&merge.held);
    }
}
