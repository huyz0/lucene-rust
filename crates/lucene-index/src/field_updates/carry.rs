//! `IndexWriter.commitMergedDeletesAndUpdates`' doc-values half: what a
//! merge's source gained while the merge read an older generation of it.
//!
//! Java buffers the updates a merging segment takes (`mergingDVUpdates`) and
//! replays them. The two generations of the column say the same thing, and
//! both are on disk while the merge holds its sources' files.

use super::*;
use doc_values::{BinaryReader, NumericReader};

/// The values a field's documents have now and had not when the merge read
/// them, by merged document; `None` is a value taken away.
pub(crate) enum ChangedValues {
    Numeric(Vec<(i32, Option<i64>)>),
    Binary(Vec<(i32, Option<Vec<u8>>)>),
}

/// Documents compared at a time.
const WINDOW: usize = 4096;

/// Each field of the segment updated between its generations `old` and
/// `new`, by name, with the values that changed. `doc_id_map` is the merge's
/// map of the segment's documents, `-1` for one the merge dropped.
pub(crate) fn changed_values(
    dir: &dyn Directory,
    old: &SegmentCommitInfo,
    new: &SegmentCommitInfo,
    doc_id_map: &[i32],
) -> Result<Vec<(String, ChangedValues)>> {
    let si_bytes = dir.open(&format!("{}.si", new.segment_name))?;
    let si = segment_info::parse_for_commit(&si_bytes, new)?;
    let compound = open_compound(dir, new, &si)?;
    let read_dir: &dyn Directory = match &compound {
        Some(c) => c,
        None => dir,
    };
    let files = member_files(&si, compound.as_ref());
    let was = read_current_field_infos(read_dir, old, &files)?;
    let now = read_current_field_infos(read_dir, new, &files)?;
    let mut changed = Vec::new();
    for (index, field) in now.fields.iter().enumerate() {
        let before = was.fields.iter().position(|f| f.name == field.name);
        let gen = before.map_or(-1, |i| was.fields[i].doc_values_gen);
        if field.doc_values_gen == gen {
            continue;
        }
        let (before, after) = (before.map(|i| (old, &was, i)), Some((new, &now, index)));
        let values = if field.doc_values_type == DocValuesType::Binary {
            let open = |at: Option<(&SegmentCommitInfo, &FieldInfos, usize)>| match at {
                Some((sci, infos, i)) => {
                    let per_field = per_field_component(&infos.fields[i], "");
                    read_base_binary(read_dir, sci, &files, infos, i, &per_field)
                }
                None => Ok(None),
            };
            ChangedValues::Binary(changed_binary(
                open(before)?.as_ref(),
                open(after)?.as_ref(),
                doc_id_map,
            )?)
        } else {
            let open = |at: Option<(&SegmentCommitInfo, &FieldInfos, usize)>| match at {
                Some((sci, infos, i)) => {
                    let per_field = per_field_component(&infos.fields[i], "");
                    read_base_numeric(read_dir, sci, &files, infos, i, &per_field)
                }
                None => Ok(None),
            };
            ChangedValues::Numeric(changed_numeric(
                open(before)?.as_ref(),
                open(after)?.as_ref(),
                doc_id_map,
            )?)
        };
        changed.push((field.name.clone(), values));
    }
    Ok(changed)
}

fn changed_numeric(
    before: Option<&(doc_values::NumericEntry, Input)>,
    after: Option<&(doc_values::NumericEntry, Input)>,
    doc_id_map: &[i32],
) -> Result<Vec<(i32, Option<i64>)>> {
    let mut before = before.map(|(entry, data)| NumericReader::new(data, entry));
    let mut after = after.map(|(entry, data)| NumericReader::new(data, entry));
    let mut changed = Vec::new();
    let (mut old, mut new) = (vec![0i64; WINDOW], vec![0i64; WINDOW]);
    let (mut had, mut has) = ([0u64; WINDOW / 64], [0u64; WINDOW / 64]);
    for (window, docs) in doc_id_map.chunks(WINDOW).enumerate() {
        let start = window.saturating_mul(WINDOW) as i32;
        let fill = |reader: &mut Option<NumericReader<'_>>, values: &mut [i64], set: &mut [u64]| {
            set.fill(0);
            match reader {
                Some(r) => r.fill_window(start, &mut values[..docs.len()], set),
                None => Ok(()),
            }
        };
        fill(&mut before, &mut old, &mut had)?;
        fill(&mut after, &mut new, &mut has)?;
        for (word, (&had, &has)) in had.iter().zip(&has).enumerate() {
            let mut either = had | has;
            while either != 0 {
                let bit = either.trailing_zeros();
                either &= either.wrapping_sub(1);
                let at = word.saturating_mul(64).saturating_add(bit as usize);
                let value = |set: u64, values: &[i64]| (set >> bit & 1 == 1).then(|| values[at]);
                let now = value(has, &new);
                if docs[at] >= 0 && now != value(had, &old) {
                    changed.push((docs[at], now));
                }
            }
        }
    }
    Ok(changed)
}

fn changed_binary(
    before: Option<&(doc_values::BinaryEntry, Input)>,
    after: Option<&(doc_values::BinaryEntry, Input)>,
    doc_id_map: &[i32],
) -> Result<Vec<(i32, Option<Vec<u8>>)>> {
    let mut before = before.map(|(entry, data)| BinaryReader::new(data, entry));
    let mut after = after.map(|(entry, data)| BinaryReader::new(data, entry));
    let mut changed = Vec::new();
    for (doc, &merged) in (0..).zip(doc_id_map) {
        if merged < 0 {
            continue;
        }
        let was = match &mut before {
            Some(r) => r.value_ref(doc)?,
            None => None,
        };
        let now = match &mut after {
            Some(r) => r.value_ref(doc)?,
            None => None,
        };
        if was != now {
            changed.push((merged, now.map(<[u8]>::to_vec)));
        }
    }
    Ok(changed)
}
