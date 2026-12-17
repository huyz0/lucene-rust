//! Opt-in timing of realtime search phases: with `ACCELERATED_LIVE_TIMING`
//! set, each phase's count, total and worst time are summed and printed to
//! standard error every five seconds.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// A timed phase.
#[derive(Debug, Clone, Copy)]
pub enum Phase {
    /// Opening a view, slot locks included.
    ViewOpen = 0,
    /// Waiting for every slot's lock to open a view.
    ViewOpenLocks,
    /// Reading the requested terms of a view's buffers.
    Snapshot,
    /// Writing a chunk segment, its slot's lock waited for included.
    ChunkWrite,
    /// Building a view's reader for aggregations and sorts.
    ViewReader,
    /// A plain scored search over a view.
    PlainSearch,
    /// Building the postings overlays of a view's chunks.
    Overlay,
    /// Waiting for the lock of the buffers being flushed in a view or a
    /// snapshot.
    CoreWait,
    /// A view reader's chunks, written or found.
    ReaderChunks,
    /// A view reader's read of the buffers.
    ReaderSnapshot,
    /// A view reader's chunks given their postings.
    ReaderOverlay,
    /// A view reader's chunks appended to the reader.
    ReaderAppend,
    /// A view reader's live documents.
    ReaderLiveDocs,
    /// A plain search's chunks and tail made ready.
    PlainPrepare,
    /// A plain search's reader and postings opened.
    PlainOpen,
    /// A plain search's norms read.
    PlainNorms,
    /// A plain search's query run.
    PlainQuery,
    /// A chunk's documents decoded for their fields.
    ChunkDecode,
    /// A chunk's doc values written from the buffer's columns.
    ChunkDocValuesColumns,
    /// A chunk's doc values written from its decoded documents.
    ChunkDocValuesDecoded,
    /// A chunk's points written.
    ChunkPoints,
    /// Waiting for a buffer's slot to write a chunk of it.
    ChunkSlotWait,
    /// Writing a search's own chunk without doc values.
    ChunkLean,
    /// A k-NN search's view reader, found or built.
    KnnReader,
    /// A k-NN search over a view's reader and buffers.
    KnnSearch,
    /// The part of [`Phase::KnnSearch`] spent in the buffers' own indexes.
    KnnBuffers,
}

const PHASES: usize = 26;

const NAMES: [&str; PHASES] = [
    "view_open",
    "view_open_locks",
    "snapshot",
    "chunk_write",
    "view_reader",
    "plain_search",
    "overlay",
    "core_wait",
    "r_chunks",
    "r_snapshot",
    "r_overlay",
    "r_append",
    "r_live_docs",
    "p_prepare",
    "p_open",
    "p_norms",
    "p_query",
    "c_decode",
    "c_dv_columns",
    "c_dv_decoded",
    "c_points",
    "c_slot_wait",
    "c_lean",
    "knn_reader",
    "knn_search",
    "knn_buffers",
];

struct Sums {
    count: [AtomicU64; PHASES],
    nanos: [AtomicU64; PHASES],
    max: [AtomicU64; PHASES],
    printing: AtomicBool,
    start: Instant,
    printed: AtomicU64,
}

impl Sums {
    fn new() -> Self {
        Self {
            count: Default::default(),
            nanos: Default::default(),
            max: Default::default(),
            printing: AtomicBool::new(false),
            start: Instant::now(),
            printed: AtomicU64::new(0),
        }
    }
}

fn sums() -> Option<&'static Sums> {
    static S: OnceLock<Option<Sums>> = OnceLock::new();
    S.get_or_init(|| std::env::var_os("ACCELERATED_LIVE_TIMING").map(|_| Sums::new()))
        .as_ref()
}

/// Whether timing is on.
pub fn enabled() -> bool {
    sums().is_some()
}

/// Counts `elapsed` against `phase`.
pub fn record(phase: Phase, elapsed: Duration) {
    let Some(s) = sums() else {
        return;
    };
    record_at(s, phase, elapsed, s.start.elapsed().as_secs());
}

fn record_at(s: &Sums, phase: Phase, elapsed: Duration, secs: u64) {
    let i = phase as usize;
    let n = u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX);
    s.count[i].fetch_add(1, Ordering::Relaxed);
    s.nanos[i].fetch_add(n, Ordering::Relaxed);
    s.max[i].fetch_max(n, Ordering::Relaxed);
    let last = s.printed.load(Ordering::Relaxed);
    if secs >= last.saturating_add(5)
        && s.printed
            .compare_exchange(last, secs, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        && !s.printing.swap(true, Ordering::Acquire)
    {
        let mut line = format!("live-timing t={secs}s");
        for (k, name) in NAMES.iter().enumerate() {
            let c = s.count[k].swap(0, Ordering::Relaxed);
            let t = s.nanos[k].swap(0, Ordering::Relaxed);
            let m = s.max[k].swap(0, Ordering::Relaxed);
            if c > 0 {
                let avg = t.checked_div(c).unwrap_or(0);
                line.push_str(&format!(
                    " {name}: n={c} avg={:.2}ms max={:.2}ms;",
                    avg as f64 / 1e6,
                    m as f64 / 1e6
                ));
            }
        }
        eprintln!("{line}");
        s.printing.store(false, Ordering::Release);
    }
}

/// Runs `f`, counting its time against `phase` when timing is on.
pub fn timed<T>(phase: Phase, f: impl FnOnce() -> T) -> T {
    if !enabled() {
        return f();
    }
    let t = Instant::now();
    let out = f();
    record(phase, t.elapsed());
    out
}

/// Counts the time until it is dropped against its phase.
#[derive(Debug)]
pub struct Timer(Option<(Phase, Instant)>);

impl Drop for Timer {
    fn drop(&mut self) {
        if let Some((phase, t)) = self.0 {
            record(phase, t.elapsed());
        }
    }
}

/// Times consecutive phases: each [`Laps::lap`] ends one.
#[derive(Debug)]
pub struct Laps(Option<Instant>);

impl Laps {
    /// Starts the first phase now.
    pub fn start() -> Self {
        Laps(enabled().then(Instant::now))
    }

    /// Ends `phase`, the next starting now.
    pub fn lap(&mut self, phase: Phase) {
        if let Some(at) = self.0 {
            let now = Instant::now();
            record(phase, now.saturating_duration_since(at));
            self.0 = Some(now);
        }
    }
}

/// A [`Timer`] for `phase`, doing nothing when timing is off.
pub fn start(phase: Phase) -> Timer {
    Timer(enabled().then(|| (phase, Instant::now())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_windows_reset_once_per_five_seconds() {
        let s = Sums::new();
        let phase = Phase::ViewOpen;
        let i = phase as usize;
        record_at(&s, phase, Duration::from_nanos(8), 2);
        record_at(&s, phase, Duration::from_nanos(3), 4);
        assert_eq!(s.count[i].load(Ordering::Relaxed), 2);
        assert_eq!(s.nanos[i].load(Ordering::Relaxed), 11);
        assert_eq!(s.max[i].load(Ordering::Relaxed), 8);
        record_at(&s, Phase::PlainSearch, Duration::ZERO, 5);
        for value in [&s.count[i], &s.nanos[i], &s.max[i]] {
            assert_eq!(value.load(Ordering::Relaxed), 0);
        }
        assert!(!s.printing.load(Ordering::Relaxed));
        record_at(&s, phase, Duration::from_nanos(1), 5);
        assert_eq!(s.count[i].load(Ordering::Relaxed), 1);
        assert_eq!(s.printed.load(Ordering::Relaxed), 5);
        record_at(&s, phase, Duration::ZERO, 10);
        assert_eq!(s.count[i].load(Ordering::Relaxed), 0);
    }

    #[test]
    fn enabled_timers_count_each_completed_phase_once() {
        // The setting is process-wide and cached on first use. Isolate it
        // from tests that run searches concurrently in this binary.
        if std::env::var_os("LUCENE_TIMING_TEST_CHILD").is_none() {
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "live_timing::tests::enabled_timers_count_each_completed_phase_once",
                ])
                .env("LUCENE_TIMING_TEST_CHILD", "1")
                .env("ACCELERATED_LIVE_TIMING", "1")
                .output()
                .unwrap();
            assert!(child.status.success(), "{child:?}");
            assert!(
                String::from_utf8_lossy(&child.stdout).contains("1 passed"),
                "{child:?}"
            );
            return;
        }
        let s = sums().unwrap();
        assert_eq!(timed(Phase::Snapshot, || 42), 42);
        drop(start(Phase::Overlay));
        let mut laps = Laps::start();
        laps.lap(Phase::CoreWait);
        laps.lap(Phase::ViewReader);
        for phase in [
            Phase::Snapshot,
            Phase::Overlay,
            Phase::CoreWait,
            Phase::ViewReader,
        ] {
            assert_eq!(s.count[phase as usize].load(Ordering::Relaxed), 1);
        }
    }
}
