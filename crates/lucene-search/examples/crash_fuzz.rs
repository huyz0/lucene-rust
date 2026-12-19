//! The crash fuzzer: a seeded, replayable random operation stream
//! against a real on-disk index, crashed at a random point, then checked.
//!
//! Two kinds of crash:
//!
//! - **Power loss** (default). The writer runs over a
//!   [`CrashingDirectory`], which fails the n-th directory operation and
//!   every one after it -- n drawn uniformly over the whole run, so crashes
//!   land inside flushes, merges, `prepare_commit`, `finish_commit` and
//!   between the two -- and then rewrites the directory into a state a power
//!   loss could leave: unsynced files kept, truncated, zeroed or gone, and
//!   only a prefix of the unpublished creates, renames and deletes.
//! - **`kill -9`** (`--kill`). A child process runs the same stream over a
//!   plain directory and is killed at a random moment. The page cache
//!   survives this, so it tests process death, not `fsync` ordering.
//! - **Concurrent power loss** (`--concurrent`). Several threads update and
//!   delete through a `ConcurrentIndexWriter`, with its merge thread and a
//!   committer, over the crashing directory. What survives must be a clean
//!   prefix of the operations by sequence number, reaching at least the last
//!   commit that returned.
//!
//! Each seed also draws its conditions: an operation mix (balanced, update-,
//! delete-, commit- or flush-heavy), the buffer size and the merge policy's
//! shape -- so seeds spread over conditions rather than repeating one.
//!
//! After either, the checks are the milestone's:
//!
//! 1. The index opens.
//! 2. What it holds is **exactly** the last durable commit -- every live
//!    document by id and version, nothing partial, no deleted document back.
//!    A crash *during* a commit may leave that commit or the one before;
//!    nothing else.
//! 3. This port's `CheckIndex` passes, and real Lucene's too with
//!    `--java-cp` (`org.apache.lucene.index.CheckIndex`).
//! 4. A writer reopened on it recovers: it adds a document, commits, and the
//!    result passes 2 and 3 again.
//!
//! The restarted side reads through `FsDirectory` for even seeds and
//! `MmapDirectory` for odd ones.
//!
//! Every document carries `id` (a unique term, so updates and deletes can
//! find it) and two numeric doc values, `idn` (the id again) and `ver` (its
//! version, bumped by every update). This port's reader returns doc ids, not
//! stored documents, so `idn`/`ver` are how the check reads the index back.
//!
//! Usage:
//!
//! ```text
//! crash_fuzz [--seeds A..B | --seed S] [--duration SECS] [--ops N]
//!            [--kill | --concurrent] [--java-cp CLASSPATH] [--dir PATH]
//! ```
//!
//! Each round owns a new child of PATH (default: the system temporary
//! directory). A failed round leaves its files there and prints the path
//! and seed. Use `--seed S` to replay the operation stream.
// Example code: see `docs/arithmetic-gate.md`'s "Test code" section.
#![allow(clippy::arithmetic_side_effects)]

#[path = "support/run_directory.rs"]
mod run_directory;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lucene_codecs::doc_values;
use lucene_codecs::field_infos::{DocValuesType, FieldInfo, IndexOptions};
use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
use lucene_index::buffered_updates::Term;
use lucene_index::concurrent_writer::ConcurrentIndexWriter;
use lucene_index::index_writer::IndexWriter;
use lucene_index::merge_policy::MergePolicyConfig;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_store::crashing_directory::CrashingDirectory;
use lucene_store::{Directory, FsDirectory, MmapDirectory};

/// id -> version: the logical content of an index.
type Model = BTreeMap<i64, i64>;

#[derive(Debug, Clone, Copy)]
enum Op {
    Add,
    Update,
    Delete,
    Flush,
    Commit,
    TwoPhaseCommit,
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Rng((z ^ (z >> 31)) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

/// The seeded stream: everything a run does is a function of the seed, so the
/// model can be replayed without the index (which is how `--kill` knows what
/// each commit held).
struct Stream {
    rng: Rng,
    next_id: i64,
    /// The writer's view: every buffered change applied.
    current: Model,
    max_buffered_docs: i32,
    segments_per_tier: usize,
    max_merge_at_once: usize,
    floor_segment_size: u64,
    /// Cumulative thresholds out of 100 for add / update / delete / flush /
    /// commit; the rest is two-phase commit. Drawn per seed from
    /// [`PROFILES`], so the seeds spread over update-, delete-, commit- and
    /// flush-heavy streams instead of all sharing one mix.
    mix: [u64; 5],
}

/// Operation mixes (cumulative percentages: add, update, delete, flush,
/// commit; the remainder two-phase commit).
const PROFILES: [[u64; 5]; 5] = [
    [58, 72, 82, 87, 95], // balanced
    [30, 75, 82, 86, 94], // update-heavy: deletes buffered against live docs
    [35, 45, 80, 85, 93], // delete-heavy: fully deleted segments, dropped ones
    [45, 58, 68, 72, 88], // commit-heavy: most crashes land in a commit
    [55, 68, 76, 94, 97], // flush-heavy: many small segments, many merges
];

impl Stream {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        // Small enough that `add_document` flushes on its own between
        // commits, so crashes land inside automatic flushes too.
        let max_buffered_docs = 2 + rng.below(15) as i32;
        let segments_per_tier = 2 + rng.below(4) as usize;
        let max_merge_at_once = 2 + rng.below(9) as usize;
        // A small floor merges eagerly; a huge one treats every segment as
        // tiny, so merges become rare and wide.
        let floor_segment_size = if rng.below(2) == 0 { 1 << 12 } else { 1 << 30 };
        let mix = PROFILES[rng.below(PROFILES.len() as u64) as usize];
        Stream {
            rng,
            next_id: 0,
            current: Model::new(),
            max_buffered_docs,
            segments_per_tier,
            max_merge_at_once,
            floor_segment_size,
            mix,
        }
    }

    /// The next operation, and the document or term it acts on.
    fn next_op(&mut self) -> (Op, i64) {
        let roll = self.rng.below(100);
        let existing = |s: &mut Self| -> Option<i64> {
            if s.current.is_empty() {
                return None;
            }
            let n = s.rng.below(s.current.len() as u64) as usize;
            s.current.keys().nth(n).copied()
        };
        let [add, update, delete, flush, commit] = self.mix;
        if roll < add {
            let id = self.next_id;
            self.next_id += 1;
            (Op::Add, id)
        } else if roll < update {
            match existing(self) {
                Some(id) => (Op::Update, id),
                None => self.next_op(),
            }
        } else if roll < delete {
            match existing(self) {
                Some(id) => (Op::Delete, id),
                None => self.next_op(),
            }
        } else if roll < flush {
            (Op::Flush, 0)
        } else if roll < commit {
            (Op::Commit, 0)
        } else {
            (Op::TwoPhaseCommit, 0)
        }
    }

    /// Applies a document change to the model.
    fn apply(&mut self, op: Op, id: i64) {
        match op {
            Op::Add => {
                self.current.insert(id, 0);
            }
            Op::Update => {
                *self.current.get_mut(&id).expect("updated id exists") += 1;
            }
            Op::Delete => {
                self.current.remove(&id);
            }
            _ => {}
        }
    }
}

fn field(name: &str, number: i32) -> FieldInfo {
    FieldInfo::new(name, number)
}

fn schema() -> Vec<FieldInfo> {
    vec![
        FieldInfo {
            index_options: IndexOptions::Docs,
            omit_norms: true,
            ..field("id", 0)
        },
        FieldInfo {
            doc_values_type: DocValuesType::Numeric,
            ..field("idn", 1)
        },
        FieldInfo {
            doc_values_type: DocValuesType::Numeric,
            ..field("ver", 2)
        },
    ]
}

fn document(id: i64, version: i64) -> Document {
    Document {
        fields: vec![
            StoredField {
                field_number: 0,
                value: FieldValue::String(format!("i{id}")),
            },
            StoredField {
                field_number: 1,
                value: FieldValue::Long(id),
            },
            StoredField {
                field_number: 2,
                value: FieldValue::Long(version),
            },
        ],
    }
}

fn id_term(id: i64) -> Term {
    Term {
        field: "id".to_string(),
        bytes: format!("i{id}").into_bytes(),
    }
}

fn open_writer<'d>(
    dir: &'d dyn Directory,
    stream: &Stream,
) -> lucene_index::index_writer::Result<IndexWriter<'d>> {
    let mut writer = IndexWriter::open(
        dir,
        schema(),
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor: 5,
            bugfix: 0,
        },
    )?;
    writer.set_postings_field(Some("id"))?;
    writer.set_doc_values_field(Some("idn"))?;
    writer.add_doc_values_field("ver")?;
    writer.set_max_buffered_docs(stream.max_buffered_docs)?;
    writer.set_ram_buffer_size_mb(4096.0)?;
    writer.set_merge_policy(Some(MergePolicyConfig {
        max_merge_at_once: stream.max_merge_at_once,
        segments_per_tier: stream.segments_per_tier as f64,
        max_merged_segment_size: 1 << 30,
        floor_segment_size: stream.floor_segment_size,
        ..MergePolicyConfig::default()
    }));
    Ok(writer)
}

/// What a run left for the check: the last commit known durable, and a commit
/// that was in flight when the crash hit (which may or may not have landed).
#[derive(Debug, Default)]
struct Outcome {
    committed: Model,
    /// The commit in flight when the crash hit -- set only when the crash came
    /// **after** that commit's `segments_N` rename, since before it the commit
    /// must not be visible. (`--kill` cannot see the rename and journals the
    /// commit's start instead; see `kill_round`.)
    in_flight: Option<Model>,
    ops_done: usize,
    crashed_in: Option<Op>,
    /// A writer error that was **not** the crash: always a failure.
    error: Option<String>,
}

/// Runs `num_ops` operations of `seed`'s stream, stopping at the first error
/// (the crash). `on_commit(k, begun)` is told as commit `k` starts and ends.
fn run(
    dir: &dyn Directory,
    probe: Option<&CrashingDirectory>,
    seed: u64,
    num_ops: usize,
    mut on_commit: impl FnMut(usize, bool),
) -> Outcome {
    let mut stream = Stream::new(seed);
    let mut outcome = Outcome::default();
    let crashed = || probe.is_some_and(CrashingDirectory::crashed);
    let mut writer = match open_writer(dir, &stream) {
        Ok(w) => w,
        Err(e) => {
            if !crashed() {
                outcome.error = Some(format!("open: {e}"));
            }
            return outcome;
        }
    };
    let mut commits = 0usize;
    let mut published_before = None;
    for _ in 0..num_ops {
        let (op, id) = stream.next_op();
        let result: lucene_index::index_writer::Result<()> = match op {
            Op::Add => writer.add_document(document(id, 0)).map(drop),
            Op::Update => {
                let version = stream.current[&id] + 1;
                writer
                    .update_document(id_term(id), document(id, version))
                    .map(drop)
            }
            Op::Delete => writer.delete_documents_by_term(&[id_term(id)]).map(drop),
            Op::Flush => writer.flush(),
            Op::Commit | Op::TwoPhaseCommit => {
                published_before = probe.map(CrashingDirectory::published);
                commits += 1;
                on_commit(commits, true);
                let r = match op {
                    Op::Commit => writer.commit().map(drop),
                    _ => writer
                        .prepare_commit()
                        .and_then(|()| writer.finish_commit().map(drop)),
                };
                if r.is_ok() {
                    on_commit(commits, false);
                }
                r
            }
        };
        match result {
            Ok(()) => {
                stream.apply(op, id);
                if matches!(op, Op::Commit | Op::TwoPhaseCommit) {
                    outcome.committed = stream.current.clone();
                }
                outcome.ops_done += 1;
            }
            Err(e) => {
                if !crashed() {
                    outcome.error = Some(format!("{op:?}: {e}"));
                    break;
                }
                let published = match (probe, published_before) {
                    (Some(p), Some(before)) => p.published() > before,
                    _ => false,
                };
                if matches!(op, Op::Commit | Op::TwoPhaseCommit) && published {
                    outcome.in_flight = Some(stream.current.clone());
                }
                outcome.crashed_in = Some(op);
                break;
            }
        }
    }
    outcome
}

/// The models of commits `1..`, replayed from the seed alone.
fn commit_models(seed: u64, num_ops: usize) -> Vec<Model> {
    let mut stream = Stream::new(seed);
    let mut models = vec![Model::new()];
    for _ in 0..num_ops {
        let (op, id) = stream.next_op();
        stream.apply(op, id);
        if matches!(op, Op::Commit | Op::TwoPhaseCommit) {
            models.push(stream.current.clone());
        }
    }
    models
}

/// Reads the index's logical content, or why it could not.
fn read_model(dir: &dyn Directory) -> Result<Option<Model>, String> {
    let files = dir.list_all().map_err(|e| e.to_string())?;
    if !files.iter().any(|f| f.starts_with("segments_")) {
        return Ok(None);
    }
    let reader = DirectoryReader::open(dir).map_err(|e| format!("open: {e}"))?;
    let mut model = Model::new();
    for segment in reader.segment_readers() {
        let number = |name: &str| {
            segment
                .field_infos()
                .fields
                .iter()
                .find(|f| f.name == name)
                .map(|f| f.number)
        };
        let (Some(idn), Some(ver)) = (number("idn"), number("ver")) else {
            return Err("a segment lacks idn/ver".to_string());
        };
        let column = |n: i32| {
            segment
                .doc_values_for_field(n)
                .and_then(|(meta, data)| meta.numeric_entry(n).map(|e| (e, data)))
                .ok_or_else(|| format!("no doc values for field {n}"))
        };
        let (idn_entry, idn_data) = column(idn)?;
        let (ver_entry, ver_data) = column(ver)?;
        for doc in 0..segment.max_doc {
            if segment.live_docs().is_some_and(|l| !l.get(doc as usize)) {
                continue;
            }
            let read = |data, entry, doc| {
                doc_values::numeric_value(data, entry, doc)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("doc {doc} has no value"))
            };
            let id = read(idn_data, idn_entry, doc)?;
            let version = read(ver_data, ver_entry, doc)?;
            if model.insert(id, version).is_some() {
                return Err(format!("id {id} is live twice"));
            }
        }
    }
    Ok(Some(model))
}

fn check_index(dir: &dyn Directory, path: &Path, java_cp: Option<&str>) -> Result<(), String> {
    let results = lucene_index::check_index::check_directory(dir).map_err(|e| e.to_string())?;
    for result in &results {
        if !result.all_passed() {
            return Err(format!(
                "CheckIndex {}: {:?}",
                result.segment_name,
                result.failures()
            ));
        }
    }
    if let Some(cp) = java_cp {
        let out = std::process::Command::new("java")
            .args(["-cp", cp, "org.apache.lucene.index.CheckIndex"])
            .arg(path)
            .output()
            .map_err(|e| format!("java: {e}"))?;
        check_java_report(
            // check_directory starts with one commit result, followed by the leaves.
            results.iter().skip(1).count(),
            out.status.success(),
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
        )?;
    }
    Ok(())
}

fn check_java_report(
    segments: usize,
    success: bool,
    text: &str,
    stderr: &str,
) -> Result<(), String> {
    let found = text
        .split_whitespace()
        .find_map(|w| w.strip_prefix("numSegments="))
        .and_then(|n| n.parse::<usize>().ok());
    if success && found == Some(segments) && text.contains("No problems were detected") {
        return Ok(());
    }
    let tail: Vec<&str> = text.lines().rev().take(15).collect();
    Err(format!(
        "Lucene CheckIndex failed (segments {found:?}, expected {segments}):\n{}\n{stderr}",
        tail.into_iter().rev().collect::<Vec<_>>().join("\n")
    ))
}

#[test]
fn java_must_check_the_whole_commit() {
    let clean = "segments_3 numSegments=2\nNo problems were detected";
    check_java_report(2, true, clean, "").unwrap();
    assert!(check_java_report(1, true, clean, "").is_err());
    assert!(check_java_report(2, true, "", "").is_err());
    assert!(check_java_report(2, true, "numSegments=2\nFAILED", "").is_err());
    assert!(check_java_report(2, false, "", "java startup failed")
        .unwrap_err()
        .contains("java startup failed"));
}

/// Checks 1-4 over the crashed index at `path`, given which states it may
/// legitimately hold.
fn check_after_crash(
    seed: u64,
    path: &Path,
    allowed: &[&Model],
    java_cp: Option<&str>,
) -> Result<&'static str, String> {
    let dir = restart_dir(path, seed);
    let visible = read_model(dir.as_ref())?.unwrap_or_default();
    let which = allowed.iter().position(|m| **m == visible).ok_or_else(|| {
        let describe = |m: &Model| format!("{} docs", m.len());
        format!(
            "visible state ({}) is none of the allowed ones ({}){}",
            describe(&visible),
            allowed
                .iter()
                .map(|m| describe(m))
                .collect::<Vec<_>>()
                .join(", "),
            first_difference(&visible, allowed[0])
        )
    })?;
    let has_commit = dir
        .list_all()
        .map_err(|e| e.to_string())?
        .iter()
        .any(|f| f.starts_with("segments_"));
    if has_commit {
        check_index(dir.as_ref(), path, java_cp)?;
    }

    // Recovery: a new writer must clean up and carry on.
    let stream = Stream::new(seed);
    let mut writer = open_writer(dir.as_ref(), &stream).map_err(|e| format!("reopen: {e}"))?;
    let marker = 1_000_000_000;
    writer
        .add_document(document(marker, 7))
        .map_err(|e| format!("recovery add: {e}"))?;
    writer
        .commit()
        .map_err(|e| format!("recovery commit: {e}"))?;
    drop(writer);
    let mut expected = visible.clone();
    expected.insert(marker, 7);
    let recovered = read_model(restart_dir(path, seed).as_ref())?.unwrap_or_default();
    if recovered != expected {
        return Err(format!(
            "after recovery: {} docs, want {}{}",
            recovered.len(),
            expected.len(),
            first_difference(&recovered, &expected)
        ));
    }
    check_index(restart_dir(path, seed).as_ref(), path, java_cp)?;
    check_only_live_files(restart_dir(path, seed).as_ref())?;
    Ok(if which == 0 {
        "last commit"
    } else {
        "in-flight commit"
    })
}

/// After the recovery commit, the directory holds exactly what that commit
/// references -- `IndexFileDeleter` has reclaimed every leftover of the crash
/// (an orphaned `pending_segments_N`, a half-written segment, a superseded
/// commit).
fn check_only_live_files(dir: &dyn Directory) -> Result<(), String> {
    let infos = lucene_index::segment_infos::read_latest(dir).map_err(|e| e.to_string())?;
    let mut live: BTreeSet<String> = BTreeSet::new();
    live.insert(format!(
        "segments_{}",
        lucene_util::base36::to_base36(infos.generation)
    ));
    for sci in &infos.segments {
        let si_bytes = dir
            .open(&format!("{}.si", sci.segment_name))
            .map_err(|e| e.to_string())?;
        let si = lucene_index::segment_info::parse(&si_bytes, &sci.segment_id)
            .map_err(|e| e.to_string())?;
        live.extend(sci.files(&si.files));
    }
    let leftovers: Vec<String> = dir
        .list_all()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|f| !live.contains(f) && f != "write.lock")
        .collect();
    if leftovers.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "files the recovered commit does not reference: {leftovers:?}"
        ))
    }
}

fn first_difference(got: &Model, want: &Model) -> String {
    for (id, v) in want {
        match got.get(id) {
            Some(g) if g == v => {}
            Some(g) => return format!("; id {id} at version {g}, want {v}"),
            None => return format!("; id {id} missing"),
        }
    }
    for (id, v) in got {
        if !want.contains_key(id) {
            return format!("; id {id} (version {v}) should not be there");
        }
    }
    String::new()
}

/// The directory a restarted process reads the crashed index through:
/// `FsDirectory` for even seeds, `MmapDirectory` for odd ones, so both
/// backends see every kind of crash.
fn restart_dir(path: &Path, seed: u64) -> Box<dyn Directory> {
    if seed.is_multiple_of(2) {
        Box::new(FsDirectory::open(path))
    } else {
        Box::new(MmapDirectory::open(path))
    }
}

/// Each round starts empty. Clean up only after every check passed and
/// every directory handle owned by the round has been dropped.
fn in_round_directory<T>(
    parent: &Path,
    run: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let base = run_directory::create(parent, "crash-fuzz")
        .map_err(|e| format!("create round under {}: {e}", parent.display()))?;
    let result = run(&base).map_err(|e| format!("{}: {e}", base.display()))?;
    std::fs::remove_dir_all(&base).map_err(|e| format!("remove {}: {e}", base.display()))?;
    Ok(result)
}

fn fresh(dir: PathBuf) -> Result<PathBuf, String> {
    std::fs::create_dir(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    Ok(dir)
}

/// What one round saw, for the per-run evidence check in `main`.
struct Round {
    summary: String,
    /// "last commit" or "in-flight commit".
    visible: &'static str,
    crashed_in: Option<Op>,
    crash_point: String,
    killed_mid_run: bool,
}

/// One power-loss round for `seed`.
fn power_loss_round(
    seed: u64,
    base: &Path,
    num_ops: usize,
    java_cp: Option<&str>,
) -> Result<Round, String> {
    // A crash-free run measures how many directory operations the stream
    // makes, so the crash point is uniform over all of them. It must also
    // *be* crash-free: a writer error here would otherwise shrink the range
    // and pass every round.
    let dry = fresh(base.join("dry"))?;
    let dir = CrashingDirectory::new(&dry, seed);
    let dry_run = run(&dir, Some(&dir), seed, num_ops, |_, _| {});
    if let Some(error) = dry_run.error {
        return Err(format!("the crash-free run failed: {error}"));
    }
    if dry_run.ops_done != num_ops {
        return Err(format!(
            "the crash-free run stopped after {} ops",
            dry_run.ops_done
        ));
    }
    let total = dir.ops().max(1);

    let path = fresh(base.join("crash"))?;
    let dir = CrashingDirectory::new(&path, seed);
    let crash_at = 1 + Rng::new(seed ^ 0xc4a5_4000).below(total);
    dir.crash_after(crash_at);
    let outcome = run(&dir, Some(&dir), seed, num_ops, |_, _| {});
    if let Some(error) = outcome.error {
        return Err(format!("a writer error that is not the crash: {error}"));
    }
    let crash_point = dir.crash_point().unwrap_or_default();
    let loss = dir.power_loss().map_err(|e| format!("power loss: {e}"))?;
    let mut allowed = vec![&outcome.committed];
    if let Some(m) = &outcome.in_flight {
        allowed.push(m);
    }
    let visible = check_after_crash(seed, &path, &allowed, java_cp)
        .map_err(|why| format!("crash at dir op {crash_at}/{total} ({crash_point}): {why}"))?;
    Ok(Round {
            summary: format!(
                "crash at dir op {crash_at}/{total} ({crash_point}) in {:?} after {} ops; kept {}/{} unpublished changes, {} unsynced files; visible = {visible}",
                outcome.crashed_in,
                outcome.ops_done,
                loss.kept_events,
                loss.pending_events,
                loss.damaged.len()
            ),
            visible,
            crashed_in: outcome.crashed_in,
            crash_point,
            killed_mid_run: false,
        })
}

/// One concurrent round: `2 + seed % 3` threads updating and deleting their
/// own ids through a `ConcurrentIndexWriter` over the crashing directory,
/// its merge thread running, and a committer committing between them -- the
/// crash lands wherever the directory operation count says, in a flush, a
/// merge, a commit or its cut, on whichever thread happens to be there. The
/// visible state must then be a **clean prefix** of the operations by
/// sequence number, no shorter than the last commit that returned: every
/// operation up to some point, none after it.
fn concurrent_round(
    seed: u64,
    base: &Path,
    num_ops: usize,
    java_cp: Option<&str>,
) -> Result<Round, String> {
    let dry = fresh(base.join("dry"))?;
    let dir = CrashingDirectory::new(&dry, seed);
    let dry_run = concurrent_run(&dir, seed, num_ops);
    if let Some(error) = dry_run.error {
        return Err(format!("the crash-free run failed: {error}"));
    }
    let total = dir.ops().max(1);

    let path = fresh(base.join("crash"))?;
    let dir = CrashingDirectory::new(&path, seed);
    let crash_at = 1 + Rng::new(seed ^ 0xc0c0_4000).below(total);
    dir.crash_after(crash_at);
    let mut run = concurrent_run(&dir, seed, num_ops);
    if let Some(error) = &run.error {
        return Err(format!("a writer error that is not the crash: {error}"));
    }
    let crash_point = dir.crash_point().unwrap_or_default();
    dir.power_loss().map_err(|e| format!("power loss: {e}"))?;

    let visible = read_model(restart_dir(&path, seed).as_ref())?.unwrap_or_default();
    let past_commit = run
        .operations_past_commit(&visible)
        .map_err(|why| format!("crash at dir op {crash_at}/{total} ({crash_point}): {why}"))?;
    let visible_label = if past_commit == 0 {
        "last commit"
    } else {
        "in-flight commit"
    };
    // CheckIndex, then recovery by a new writer, as for every other round.
    check_after_crash(seed, &path, &[&visible], java_cp)
        .map_err(|why| format!("crash at dir op {crash_at}/{total} ({crash_point}): {why}"))?;
    Ok(Round {
            summary: format!(
                "concurrent, {} threads: crash at dir op {crash_at}/{total} ({crash_point}) after {} ops, {} commits; visible = {visible_label} ({past_commit} ops past it)",
                concurrent_threads(seed),
                run.ops.len(),
                run.commits
            ),
            visible: visible_label,
            crashed_in: None,
            crash_point,
            killed_mid_run: false,
        })
}

fn concurrent_threads(seed: u64) -> usize {
    2 + (seed % 3) as usize
}

fn apply_op(model: &mut Model, &(_, id, version): &(i64, i64, Option<i64>)) {
    match version {
        Some(v) => model.insert(id, v),
        None => model.remove(&id),
    };
}

struct InterruptedOp {
    id: i64,
    version: Option<i64>,
    // The previous successful write by this worker, even on another ID.
    predecessor: Option<i64>,
}

/// What a concurrent run did: each operation that returned, with its
/// sequence number; the operations that failed (at most one per thread);
/// the sequence number of the last commit that returned.
#[derive(Default)]
struct ConcurrentRun {
    ops: Vec<(i64, i64, Option<i64>)>,
    uncertain: Vec<InterruptedOp>,
    last_commit: i64,
    commits: usize,
    error: Option<String>,
}

impl ConcurrentRun {
    fn operations_past_commit(&mut self, visible: &Model) -> Result<usize, String> {
        // The ops in sequence order; the prefix up to the last returned commit
        // is the least the index may hold.
        let ops = &mut self.ops;
        ops.sort_by_key(|&(seq, _, _)| seq);
        let mut prefix = Model::new();
        let mut i = 0;
        while i < ops.len() && ops[i].0 <= self.last_commit {
            apply_op(&mut prefix, &ops[i]);
            i += 1;
        }
        let committed = i;
        loop {
            // Each worker has its own IDs. An interrupted write can be
            // visible only after all earlier writes by that worker.
            let through = i.checked_sub(1).map(|last| ops[last].0);
            let ids: BTreeSet<_> = prefix.keys().chain(visible.keys()).copied().collect();
            let mut interrupted = 0;
            let matches = ids.into_iter().all(|id| {
                let got = visible.get(&id);
                if prefix.get(&id) == got {
                    return true;
                }
                interrupted += 1;
                self.uncertain.iter().any(|op| {
                    op.id == id && op.version.as_ref() == got && op.predecessor <= through
                })
            });
            if matches {
                return Ok(i - committed + interrupted);
            }
            let Some(op) = ops.get(i) else { break };
            apply_op(&mut prefix, op);
            i += 1;
        }
        Err(            format!(
                "visible state ({} docs) is no prefix of the {} ops at or past the last commit (seq {}){}",
                visible.len(),
                ops.len(),
                self.last_commit,
                first_difference(visible, &prefix)
            )
        )
    }
}

fn concurrent_run(dir: &CrashingDirectory, seed: u64, num_ops: usize) -> ConcurrentRun {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Mutex;

    let stream = Stream::new(seed);
    let threads = concurrent_threads(seed);
    let mut out = ConcurrentRun::default();
    let writer =
        match open_writer(dir, &stream).and_then(|w| ConcurrentIndexWriter::new(w, threads)) {
            Ok(w) => w,
            Err(e) => {
                if !dir.crashed() {
                    out.error = Some(format!("open: {e}"));
                }
                return out;
            }
        };
    let stop = AtomicBool::new(false);
    let working = AtomicUsize::new(threads);
    let shared = Mutex::new(ConcurrentRun::default());
    let fail = |what: String| {
        let mut s = shared.lock().unwrap();
        s.error.get_or_insert(what);
    };
    std::thread::scope(|scope| {
        let merger = scope.spawn(|| writer.run_merges(&stop));
        for t in 0..threads {
            let (writer, stop, working, shared, fail) = (&writer, &stop, &working, &shared, &fail);
            scope.spawn(move || {
                let mut rng = Rng::new(seed ^ ((t as u64 + 1) << 40));
                let mut predecessor = None;
                let mut versions: BTreeMap<i64, i64> = BTreeMap::new();
                for _ in 0..num_ops / threads {
                    if stop.load(Ordering::Acquire) || dir.crashed() {
                        break;
                    }
                    let id = (t as i64) * 1_000_000 + rng.below(40) as i64;
                    let roll = rng.below(100);
                    let (result, after) = if roll < 75 || !versions.contains_key(&id) {
                        let v = versions.get(&id).map_or(0, |v| v + 1);
                        (
                            writer.update_document(id_term(id), document(id, v)),
                            Some(v),
                        )
                    } else {
                        (writer.delete_documents_by_term(&[id_term(id)]), None)
                    };
                    match result {
                        Ok(seq) => {
                            match after {
                                Some(v) => versions.insert(id, v),
                                None => versions.remove(&id),
                            };
                            predecessor = Some(seq);
                            shared.lock().unwrap().ops.push((seq, id, after));
                        }
                        Err(e) => {
                            if dir.crashed() {
                                shared.lock().unwrap().uncertain.push(InterruptedOp {
                                    id,
                                    version: after,
                                    predecessor,
                                });
                            } else {
                                fail(format!("thread {t}: {e}"));
                            }
                            break;
                        }
                    }
                }
                working.fetch_sub(1, Ordering::AcqRel);
            });
        }
        // The committer.
        let mut rng = Rng::new(seed ^ 0x00c0_ffee);
        loop {
            let last = working.load(Ordering::Acquire) == 0;
            if dir.crashed() {
                break;
            }
            match writer.commit() {
                Ok(seq) => {
                    let mut s = shared.lock().unwrap();
                    s.last_commit = seq;
                    s.commits += 1;
                }
                Err(e) => {
                    if !dir.crashed() {
                        fail(format!("commit: {e}"));
                    }
                    break;
                }
            }
            if last {
                break;
            }
            std::thread::sleep(Duration::from_micros(200 + rng.below(3000)));
        }
        stop.store(true, Ordering::Release);
        match merger.join() {
            Err(_) => fail("merge thread panicked".to_owned()),
            Ok(Err(e)) if !dir.crashed() => fail(format!("merge thread: {e}")),
            _ => {}
        }
    });
    let s = shared.into_inner().unwrap();
    out.ops = s.ops;
    out.uncertain = s.uncertain;
    out.last_commit = s.last_commit;
    out.commits = s.commits;
    out.error = s.error;
    out
}

/// The child side of `--kill`: runs the stream to the end over a plain
/// directory, writing commit boundaries to a separate file. This tests
/// process termination with the OS page cache intact, not journal fsync.
fn child(seed: u64, path: &Path, num_ops: usize) {
    use std::io::Write;
    let dir = FsDirectory::open(path);
    let mut journal = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path.with_extension("journal"))
        .expect("journal");
    let outcome = run(&dir, None, seed, num_ops, |k, begun| {
        let line = format!("{} {k}\n", if begun { "begin" } else { "end" });
        journal.write_all(line.as_bytes()).expect("journal");
    });
    // Nothing crashes this process but the kill, so any error is the
    // writer's: exit 2, which the parent reports as a failure.
    if outcome.error.is_some() || outcome.ops_done != num_ops {
        eprintln!("child: {:?} after {} ops", outcome.error, outcome.ops_done);
        std::process::exit(2);
    }
}

fn child_interrupted(status: std::process::ExitStatus, requested: bool) -> Result<bool, String> {
    if status.success() {
        return Ok(false);
    }
    #[cfg(unix)]
    let killed = std::os::unix::process::ExitStatusExt::signal(&status) == Some(9);
    #[cfg(not(unix))]
    let killed = status.code().is_none();
    if requested && killed {
        Ok(true)
    } else {
        Err(format!("the child failed on its own: {status}"))
    }
}

fn wait_or_interrupt(
    child: &mut std::process::Child,
    delay: Duration,
) -> std::io::Result<(std::process::ExitStatus, bool)> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((status, false));
        }
        if started.elapsed() >= delay {
            let requested = child.kill().is_ok();
            return Ok((child.wait()?, requested));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// One `kill -9` round for `seed`.
fn kill_round(
    seed: u64,
    base: &Path,
    num_ops: usize,
    java_cp: Option<&str>,
) -> Result<Round, String> {
    let path = fresh(base.join("kill"))?;
    let journal = path.with_extension("journal");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new(exe)
        .args(["--child", &seed.to_string(), "--ops", &num_ops.to_string()])
        .arg(&path)
        .spawn()
        .map_err(|e| format!("spawn: {e}"))?;
    let delay = Duration::from_millis(5 + Rng::new(seed ^ 0x4b11).below(400));
    let (status, requested) = wait_or_interrupt(&mut child, delay).map_err(|e| e.to_string())?;
    let killed_mid_run = child_interrupted(status, requested)?;

    let text = std::fs::read_to_string(&journal).unwrap_or_default();
    let (mut ended, mut begun) = (0usize, 0usize);
    for line in text.lines() {
        let mut parts = line.split(' ');
        let (kind, k) = (parts.next(), parts.next().and_then(|k| k.parse().ok()));
        match (kind, k) {
            (Some("begin"), Some(k)) => begun = k,
            (Some("end"), Some(k)) => ended = k,
            _ => {}
        }
    }
    let models = commit_models(seed, num_ops);
    let mut allowed = vec![&models[ended]];
    if begun > ended {
        allowed.push(&models[begun]);
    }
    let visible = check_after_crash(seed, &path, &allowed, java_cp).map_err(|why| {
        format!(
            "killed after {} ms, commits ended {ended}, begun {begun}: {why}",
            delay.as_millis()
        )
    })?;
    Ok(Round {
        summary: format!(
            "killed after {} ms ({}), commits ended {ended}, begun {begun}; visible = {visible}",
            delay.as_millis(),
            if killed_mid_run {
                "mid-run"
            } else {
                "had finished"
            }
        ),
        visible,
        crashed_in: None,
        crash_point: String::new(),
        killed_mid_run,
    })
}

/// What a run of rounds has exercised.
#[derive(Default)]
struct Evidence {
    last_commit: u64,
    in_flight: u64,
    in_add: u64,
    in_two_phase: u64,
    at_publish_rename: u64,
    killed_mid_run: u64,
}

impl Evidence {
    fn record(&mut self, round: &Round) {
        match round.visible {
            "last commit" => self.last_commit += 1,
            _ => self.in_flight += 1,
        }
        match round.crashed_in {
            Some(Op::Add) => self.in_add += 1,
            Some(Op::TwoPhaseCommit) => self.in_two_phase += 1,
            _ => {}
        }
        if round.crash_point.starts_with("rename pending_segments_") {
            self.at_publish_rename += 1;
        }
        if round.killed_mid_run {
            self.killed_mid_run += 1;
        }
    }

    fn require_power_loss_windows(&self) -> Result<(), String> {
        let windows = [
            ("a crash visible as the last commit", self.last_commit),
            ("a crash visible as the in-flight commit", self.in_flight),
            ("a crash inside an automatic flush (add)", self.in_add),
            ("a crash inside a two-phase commit", self.in_two_phase),
            (
                "a crash at the segments_N publish rename",
                self.at_publish_rename,
            ),
        ];
        for (what, count) in windows {
            if count == 0 {
                return Err(format!("no round produced {what}"));
            }
        }
        Ok(())
    }

    fn require_kills_mid_run(&self, rounds: u64) -> Result<(), String> {
        if self.killed_mid_run * 2 < rounds {
            return Err(format!(
                "only {}/{rounds} kills landed mid-run",
                self.killed_mid_run
            ));
        }
        Ok(())
    }
}

// The wrapper retains the last three lines. Keep the retained path and the
// complete replay command visible even when Java returns a multiline report.
fn failure_report(
    seed: u64,
    ops: usize,
    mode: &str,
    cp: Option<&str>,
    parent: &Path,
    why: &str,
) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let reason = why.trim_end().replace(['\r', '\n'], " ");
    let mut replay = format!("crash_fuzz --seed {seed} --ops {ops}{mode}");
    if let Some(cp) = cp {
        replay.push_str(&format!(" --java-cp {}", quote(cp)));
    }
    replay.push_str(&format!(" --dir {}", quote(&parent.to_string_lossy())));
    format!("seed {seed}: FAIL -- {reason}\nreplay: {replay}")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| -> Option<&str> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let num_ops: usize = value("--ops").map_or(400, |v| v.parse().expect("--ops"));
    if let Some(seed) = value("--child") {
        let path = PathBuf::from(args.last().expect("child dir"));
        child(seed.parse().expect("seed"), &path, num_ops);
        return;
    }
    let (first, last) = match (value("--seed"), value("--seeds")) {
        (Some(s), _) => {
            let s: u64 = s.parse().expect("--seed");
            (s, s)
        }
        (None, Some(range)) => {
            let (a, b) = range.split_once("..").expect("--seeds A..B");
            let a: u64 = a.parse().expect("seed");
            let last = b
                .parse::<u64>()
                .expect("seed")
                .checked_sub(1)
                .filter(|&last| last >= a)
                .expect("--seeds A..B needs A < B");
            (a, last)
        }
        (None, None) => (0, 49),
    };
    let duration = value("--duration").map(|s| Duration::from_secs(s.parse().expect("--duration")));
    let kill = args.iter().any(|a| a == "--kill");
    let concurrent = args.iter().any(|a| a == "--concurrent");
    let java_cp = value("--java-cp");
    let parent = value("--dir").map_or_else(std::env::temp_dir, PathBuf::from);

    let started = Instant::now();
    let mut seed = first;
    let mut rounds = 0u64;
    let mut evidence = Evidence::default();
    loop {
        let result = in_round_directory(&parent, |base| {
            if kill {
                kill_round(seed, base, num_ops, java_cp)
            } else if concurrent {
                concurrent_round(seed, base, num_ops, java_cp)
            } else {
                power_loss_round(seed, base, num_ops, java_cp)
            }
        });
        match result {
            Ok(round) => {
                println!("seed {seed}: ok -- {}", round.summary);
                evidence.record(&round);
            }
            Err(why) => {
                let mode = if kill {
                    " --kill"
                } else if concurrent {
                    " --concurrent"
                } else {
                    ""
                };
                println!(
                    "{}",
                    failure_report(seed, num_ops, mode, java_cp, &parent, &why)
                );
                std::process::exit(1);
            }
        }
        rounds += 1;
        seed += 1;
        let done = match duration {
            Some(d) => started.elapsed() >= d,
            None => seed > last,
        };
        if done {
            break;
        }
    }
    // A fixed seed range long enough to expect every window must have hit
    // every window -- otherwise a change to the stream or the writer could
    // quietly stop exercising, say, the publish rename, and every round
    // would still pass.
    let result = if duration.is_none() && rounds >= 100 && !kill && !concurrent {
        evidence.require_power_loss_windows()
    } else if duration.is_none() && (rounds >= 20 || java_cp.is_some() && rounds >= 3) && kill {
        evidence.require_kills_mid_run(rounds)
    } else {
        Ok(())
    };
    if let Err(reason) = result {
        println!("crash_fuzz: FAIL -- {reason}");
        std::process::exit(1);
    }
    println!(
        "crash_fuzz: {rounds} {} round(s) passed in {:.1}s",
        if kill {
            "kill -9"
        } else if concurrent {
            "concurrent power-loss"
        } else {
            "power-loss"
        },
        started.elapsed().as_secs_f64()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_util::test_support::TempDir;

    /// Fixed committed documents, with no injected failure or process termination.
    fn commit(path: &Path, docs: &[(i64, i64)]) {
        let dir = FsDirectory::open(path);
        let mut writer = open_writer(&dir, &Stream::new(0)).unwrap();
        for &(id, version) in docs {
            writer.add_document(document(id, version)).unwrap();
        }
        writer.commit().unwrap();
    }

    #[test]
    fn recovery_rejects_a_wrong_version_before_adding_the_marker() {
        let tmp = TempDir::new("recovery-versions");
        commit(tmp.path(), &[(1, 2), (4, 9)]);
        let previous = Model::from([(1, 2), (4, 8)]);
        let later = Model::from([(1, 2), (4, 10)]);
        let actual = Model::from([(1, 2), (4, 9)]);
        let err = check_after_crash(0, tmp.path(), &[&previous, &later], None).unwrap_err();
        assert_eq!(err, "visible state (2 docs) is none of the allowed ones (2 docs, 2 docs); id 4 at version 9, want 8");
        let dir = FsDirectory::open(tmp.path());
        assert_eq!(read_model(&dir).unwrap(), Some(actual.clone()));
        assert_eq!(
            check_after_crash(1, tmp.path(), &[&previous, &actual], None).unwrap(),
            "in-flight commit"
        );
        let mut expected = actual;
        expected.insert(1_000_000_000, 7);
        assert_eq!(read_model(&dir).unwrap(), Some(expected));
    }

    #[test]
    fn logical_comparison_distinguishes_dropped_and_resurrected_ids() {
        let before = Model::from([(2, 4), (5, 8)]);
        let after = Model::from([(5, 8)]);
        assert_eq!(
            first_difference(&before, &after),
            "; id 2 (version 4) should not be there"
        );
        assert_eq!(first_difference(&after, &before), "; id 2 missing");
        assert!(first_difference(&after, &after).is_empty());
    }

    #[test]
    fn duplicate_live_ids_cannot_be_collapsed_into_one_model_entry() {
        let tmp = TempDir::new("duplicate-live-id");
        commit(tmp.path(), &[(7, 1), (7, 2)]);
        let dir = FsDirectory::open(tmp.path());
        assert_eq!(read_model(&dir).unwrap_err(), "id 7 is live twice");
    }

    #[test]
    fn recovery_detects_an_abandoned_pending_commit() {
        let tmp = TempDir::new("unreferenced-files");
        commit(tmp.path(), &[(1, 2)]);
        let dir = FsDirectory::open(tmp.path());
        check_only_live_files(&dir).unwrap();
        std::fs::write(tmp.join("pending_segments_2"), []).unwrap();
        assert_eq!(
            check_only_live_files(&dir).unwrap_err(),
            r#"files the recovered commit does not reference: ["pending_segments_2"]"#
        );
        assert_eq!(read_model(&dir).unwrap(), Some(Model::from([(1, 2)])));
    }

    #[test]
    fn a_writer_lock_failure_is_not_an_injected_crash() {
        let tmp = TempDir::new("recovery-writer-held");
        let dir = CrashingDirectory::new(tmp.path(), 0);
        let _held = open_writer(&dir, &Stream::new(0)).unwrap();
        let single = run(&dir, Some(&dir), 0, 0, |_, _| panic!("unexpected commit"));
        assert!(single.error.unwrap().starts_with("open: "));
        assert!(single.crashed_in.is_none());
        let concurrent = concurrent_run(&dir, 0, 0);
        assert!(concurrent.error.unwrap().starts_with("open: "));
        assert!(concurrent.ops.is_empty());
        assert!(!dir.crashed());
    }

    #[test]
    fn an_unreadable_segment_must_not_pass_check_index() {
        let tmp = TempDir::new("missing-stored-data");
        commit(tmp.path(), &[(4, 1)]);
        let dir = FsDirectory::open(tmp.path());
        check_index(&dir, tmp.path(), None).unwrap();
        let segment = &lucene_index::segment_infos::read_latest(&dir)
            .unwrap()
            .segments[0];
        let file = format!("{}.fdt", segment.segment_name);
        dir.delete_file(&file).unwrap();
        let error = check_index(&dir, tmp.path(), None).unwrap_err();
        assert!(
            error.starts_with(&format!("CheckIndex {}:", segment.segment_name)),
            "{error}"
        );
        assert!(error.contains(&file), "{error}");
    }

    #[test]
    fn round_cleanup_preserves_existing_inputs_and_failed_rounds() {
        let tmp = TempDir::new("round-ownership");
        for name in ["dry", "crash", "kill"] {
            let dir = fresh(tmp.join(name)).unwrap();
            std::fs::write(dir.join("keep"), name).unwrap();
        }
        std::fs::write(tmp.join("kill.journal"), "old").unwrap();

        let failed = in_round_directory(tmp.path(), |base| {
            let path = fresh(base.join("crash"))?;
            commit(&path, &[(3, 4)]);
            fresh(path)
        })
        .unwrap_err();
        let retained = std::fs::read_dir(tmp.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("crash-fuzz-")
            })
            .unwrap();
        assert!(failed.contains(&retained.display().to_string()));

        let completed = in_round_directory(tmp.path(), |base| {
            let path = fresh(base.join("dry"))?;
            commit(&path, &[(5, 6)]);
            check_only_live_files(&FsDirectory::open(&path))?;
            Ok(base.to_path_buf())
        })
        .unwrap();
        assert!(!completed.exists());
        assert_eq!(
            read_model(&FsDirectory::open(retained.join("crash"))).unwrap(),
            Some(Model::from([(3, 4)]))
        );
        for name in ["dry", "crash", "kill"] {
            assert_eq!(
                std::fs::read_to_string(tmp.join(name).join("keep")).unwrap(),
                name
            );
        }
        assert_eq!(
            std::fs::read_to_string(tmp.join("kill.journal")).unwrap(),
            "old"
        );
    }

    #[test]
    fn only_a_complete_sequence_prefix_can_survive_recovery() {
        let mut run = ConcurrentRun {
            ops: vec![
                (4, 2, None),
                (1, 1, Some(6)),
                (3, 1, Some(7)),
                (2, 2, Some(9)),
            ],
            uncertain: vec![
                InterruptedOp {
                    id: 3,
                    version: Some(5),
                    predecessor: None,
                },
                InterruptedOp {
                    id: 1,
                    version: None,
                    predecessor: Some(3),
                },
            ],
            last_commit: 2,
            commits: 1,
            error: None,
        };
        for (docs, past) in [
            (vec![(1, 6), (2, 9)], 0),
            (vec![(1, 7), (2, 9), (3, 5)], 2),
            (vec![(1, 6), (2, 9), (3, 5)], 1),
            (vec![(1, 7)], 2),
            (vec![(2, 9)], 2),
        ] {
            assert_eq!(
                run.operations_past_commit(&Model::from_iter(docs)),
                Ok(past)
            );
        }
        // No prefix can drop the second document while keeping the first at 6.
        let err = run
            .operations_past_commit(&Model::from([(1, 6)]))
            .unwrap_err();
        assert!(err.contains("no prefix"), "{err}");
        assert!(err.contains("seq 2"), "{err}");
        assert!(run
            .operations_past_commit(&Model::from([(1, 7), (3, 4)]))
            .is_err());
    }

    #[test]
    fn interrupted_delete_cannot_skip_an_earlier_write_by_the_same_worker() {
        let mut run = ConcurrentRun {
            ops: vec![
                (1, 1, Some(6)),
                (2, 2, Some(9)),
                (3, 2, None),
                (4, 1, Some(7)),
            ],
            last_commit: 2,
            uncertain: vec![InterruptedOp {
                id: 1,
                version: None,
                predecessor: Some(4),
            }],
            ..Default::default()
        };
        assert!(run.operations_past_commit(&Model::from([(2, 9)])).is_err());
        assert_eq!(run.operations_past_commit(&Model::new()), Ok(3));
    }

    #[test]
    fn an_exited_child_is_never_reported_as_a_requested_kill() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let finished = child.wait().unwrap();
        assert!(finished.success());
        assert_eq!(
            wait_or_interrupt(&mut child, Duration::ZERO).unwrap(),
            (finished, false)
        );
    }

    #[cfg(unix)]
    #[test]
    fn only_the_requested_kill_counts_as_an_interruption() {
        use std::os::unix::process::ExitStatusExt;
        use std::process::ExitStatus;
        assert_eq!(child_interrupted(ExitStatus::from_raw(0), true), Ok(false));
        assert_eq!(child_interrupted(ExitStatus::from_raw(9), true), Ok(true));
        for (raw, requested) in [(9, false), (11, true), (2 << 8, true)] {
            assert!(child_interrupted(ExitStatus::from_raw(raw), requested).is_err());
        }
    }

    #[test]
    fn evidence_requires_each_publish_window_and_at_least_half_the_kills() {
        let mut e = Evidence::default();
        assert!(e
            .require_power_loss_windows()
            .unwrap_err()
            .contains("last commit"));
        let mut round = Round {
            summary: String::new(),
            visible: "last commit",
            crashed_in: Some(Op::Add),
            crash_point: "create".into(),
            killed_mid_run: true,
        };
        e.record(&round);
        assert!(e
            .require_power_loss_windows()
            .unwrap_err()
            .contains("in-flight"));
        round.visible = "in-flight commit";
        round.crashed_in = Some(Op::TwoPhaseCommit);
        round.killed_mid_run = false;
        e.record(&round);
        assert!(e
            .require_power_loss_windows()
            .unwrap_err()
            .contains("rename"));
        round.crash_point = "rename pending_segments_1".into();
        e.record(&round);
        e.require_power_loss_windows().unwrap();
        e.require_kills_mid_run(2).unwrap();
        assert_eq!(
            e.require_kills_mid_run(3).unwrap_err(),
            "only 1/3 kills landed mid-run"
        );
    }

    #[test]
    fn java_failures_retain_replay_arguments_in_the_log_tail() {
        let report = failure_report(
            3,
            60,
            " --concurrent",
            Some("java's jars/*"),
            Path::new("my  runs"),
            "my  runs/run-1: error\nmore detail\n",
        );
        assert_eq!(report, "seed 3: FAIL -- my  runs/run-1: error more detail\nreplay: crash_fuzz --seed 3 --ops 60 --concurrent --java-cp 'java'\\''s jars/*' --dir 'my  runs'");
    }
}
