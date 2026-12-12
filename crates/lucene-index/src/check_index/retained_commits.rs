//! Commit metadata checks for retained generations.

use super::*;

pub(super) fn check(
    dir: &dyn Directory,
    files: &[String],
    generation: i64,
    checks: &mut Vec<Check>,
) -> segment_infos::Result<()> {
    let mut retained = Vec::new();
    for file in files {
        // Apply the same name filter and generation parser as for the latest
        // commit. A singleton non-commit listing returns -1.
        let older = last_commit_generation(std::slice::from_ref(file))?;
        if (0..generation).contains(&older) {
            retained.push((older, file));
        }
    }
    retained.sort_unstable_by_key(|&(generation, file)| std::cmp::Reverse((generation, file)));
    for (older, file) in retained {
        checks.push(check_retained_commit(dir, older, file)?);
    }
    Ok(())
}

/// `CheckIndex.checkIndex` opens older commit points because a writer must
/// read their metadata at startup. Only the latest commit's segment payloads
/// are checked.
fn check_retained_commit(
    dir: &dyn Directory,
    generation: i64,
    file: &str,
) -> segment_infos::Result<Check> {
    let name = format!("commit.retained_commit_readable:{file}");
    let fail = |reason: String| {
        Check::fail(
            &name,
            format!("could not read retained commit {file}: {reason}"),
        )
    };
    let infos = match dir
        .open(file)
        .map_err(segment_infos::Error::from)
        .and_then(|bytes| segment_infos::parse(&bytes, generation))
    {
        Err(segment_infos::Error::Store(e)) if !is_metadata_corruption(&e) => return Err(e.into()),
        Err(e) => return Ok(fail(e.to_string())),
        Ok(infos) => infos,
    };
    let mut total_docs = 0i64;
    let mut checks = Vec::new();
    for commit in &infos.segments {
        let si = match read_si(dir, commit) {
            Err(segment_info::Error::Store(e)) if !is_metadata_corruption(&e) => {
                return Err(e.into());
            }
            Err(e) => return Ok(fail(format!("{}.si: {e}", commit.segment_name))),
            Ok(si) => si,
        };
        check_deletion_counts(commit, &si, &mut checks);
        check_segment_vs_commit_header(&infos, commit, &si, &mut checks);
        if let Some(failure) = checks.iter().find(|check| !check.passed()) {
            return Ok(fail(format!(
                "{}.si: {}",
                commit.segment_name, failure.message
            )));
        }
        checks.clear();
        total_docs = total_docs.saturating_add(i64::from(si.doc_count));
    }
    if total_docs > MAX_DOCS {
        return Ok(fail(format!(
            "too many documents: an index cannot exceed {MAX_DOCS} but readers have total maxDoc={total_docs}"
        )));
    }
    Ok(Check::pass(name))
}

/// The store errors that show corrupt commit metadata. For a `.si` these
/// correspond to `CorruptIndexException | EOFException | NoSuchFileException |
/// FileNotFoundException`, which `SegmentInfos.readCommit` wraps in
/// `CorruptSegmentInfoException` (Lucene 10.6, #16476 and #16788). Other store
/// errors, such as a transient I/O failure or a closed directory, propagate.
pub(super) fn is_metadata_corruption(e: &lucene_store::Error) -> bool {
    match e {
        lucene_store::Error::Eof { .. }
        | lucene_store::Error::MalformedVarint
        | lucene_store::Error::Corrupted(_) => true,
        lucene_store::Error::Io(_) => e.is_no_such_file(),
        _ => false,
    }
}
