//! Java SegmentDocValuesProducer.openOverlay. Existing consumers take a
//! single codec column, so resolve sparse layers into one in-memory column.
//! The files on disk remain untouched until an update or merge replaces them.

use super::*;
use doc_values::{BinaryReader, DenseField, NumericReader, SortedNumericReader};

// Check the original bytes before replacing them with a newly checksummed
// in-memory representation. A later integrity check cannot recover them.
pub(super) fn verify_layer(
    data: &[u8],
    sci: &SegmentCommitInfo,
    suffix: &str,
    version: i32,
    disi: bool,
) -> Result<()> {
    use lucene_store::codec_util::{check_whole_file_footer, FOOTER_LENGTH};
    check_layer(data, sci, suffix, version, disi)?;
    check_whole_file_footer(data, data.len().saturating_sub(FOOTER_LENGTH))?;
    Ok(())
}

/// What `Lucene90DocValuesProducer` checks as it opens a data file: the
/// header (this segment's id and suffix), the version against the `.dvm`'s,
/// and the footer's shape -- not the checksum over the whole file.
pub(super) fn check_layer(
    data: &[u8],
    sci: &SegmentCommitInfo,
    suffix: &str,
    version: i32,
    disi: bool,
) -> Result<()> {
    if disi {
        doc_values::check_disi_header_footer(data, &sci.segment_id, suffix, version)?;
    } else {
        let actual = doc_values::check_data_header_footer(data, &sci.segment_id, suffix)?;
        check_version(version, actual, "dvd")?;
    }
    Ok(())
}

fn check_version(meta: i32, actual: i32, ext: &str) -> Result<()> {
    if actual != meta {
        return Err(Error::Store(lucene_store::Error::Corrupted(format!(
            "Format versions mismatch: meta={meta}, {ext}={actual}"
        ))));
    }
    Ok(())
}

// The materialized column does not carry the original skip index. Check
// it here, while the layer's files and their expected suffix are known.
pub(super) fn verify_sidecars(
    dir: &dyn Directory,
    sci: &SegmentCommitInfo,
    files: &[String],
    meta_name: &str,
    suffix: &str,
    version: i32,
) -> Result<()> {
    use lucene_store::codec_util::{check_whole_file_footer, FOOTER_LENGTH};
    let required = |ext: &str| {
        let name = format!("{}.{ext}", meta_name.trim_end_matches(".dvm"));
        if !files.contains(&name) {
            return Err(Error::Store(lucene_store::Error::Corrupted(format!(
                "{name} missing from overlay file list"
            ))));
        }
        Ok(name)
    };
    if doc_values::has_disi_file(version) {
        required("dvp")?;
    }
    if version >= doc_values::VERSION_SKIPPER_SEPARATE_FILE {
        let data = dir.open(&required("dvs")?)?;
        let actual = doc_values::check_skip_index_header_footer(&data, &sci.segment_id, suffix)?;
        check_version(version, actual, "dvs")?;
        check_whole_file_footer(&data, data.len().saturating_sub(FOOTER_LENGTH))?;
    }
    Ok(())
}

/// Resolve an incremental field to a single column for readers, updates,
/// CheckIndex and merges. Ordinary generations stay on their existing path.
pub fn open_overlay(
    dir: &dyn Directory,
    sci: &SegmentCommitInfo,
    field: &FieldInfo,
) -> Result<Option<(DocValuesMeta, Input)>> {
    let number = field.number;
    let Some((_, base, deltas)) = sci.dv_overlays.iter().find(|o| o.0 == number) else {
        return Ok(None);
    };
    let invalid = || {
        Error::Store(lucene_store::Error::Corrupted(format!(
            "{}: invalid overlay for field {number}",
            sci.segment_name
        )))
    };
    if deltas.first() != Some(&field.doc_values_gen) {
        return Err(invalid());
    }
    let component = field_per_field_component(field).ok_or_else(invalid)?;
    let live = &sci
        .dv_update_files
        .iter()
        .find(|(n, _)| *n == number)
        .ok_or_else(invalid)?
        .1;
    let si = segment_info::parse_for_commit(&dir.open(&format!("{}.si", sci.segment_name))?, sci)?;
    let compound = if *base == -1 && si.is_compound_file {
        Some(CompoundReader::open(
            dir,
            &sci.segment_name,
            &sci.segment_id,
        )?)
    } else {
        None
    };
    let mut layers = Vec::new();
    let mut only = FieldInfos {
        fields: vec![field.clone()],
    };
    for &gen in deltas.iter().chain(std::iter::once(base)) {
        if gen == -1 {
            let (source, files): (&dyn Directory, _) = match &compound {
                Some(c) => (c, c.member_files()),
                None => (dir, si.files.clone()),
            };
            let mut core = sci.clone();
            core.field_infos_gen = -1;
            let infos = read_current_field_infos(source, &core, &files)?;
            // A field added in a later update has no original column.
            if let Some(index) = infos.fields.iter().position(|f| f.number == number) {
                let original = &infos.fields[index];
                if let Some(suffix) = field_per_field_component(original) {
                    layers.push(
                        read_layer(source, sci, &files, &infos, index, &suffix, Check::All)?
                            .ok_or_else(invalid)?,
                    );
                }
            }
        } else {
            // A generation missing from this list can disappear at the next
            // deleter checkpoint even if it is still present on disk today.
            for ext in ["dvm", "dvd"] {
                if !live.contains(&generation_file_name(
                    &sci.segment_name,
                    gen,
                    &component,
                    ext,
                )) {
                    return Err(invalid());
                }
            }
            only.fields[0].doc_values_gen = gen;
            layers.push(
                read_layer(dir, sci, live, &only, 0, &component, Check::All)?
                    .ok_or_else(invalid)?,
            );
        }
    }
    let id = &sci.segment_id;
    let max_doc = si.doc_count;
    let suffix = generation_segment_suffix(field.doc_values_gen, &component);
    let mut nums = Vec::new();
    let mut bins = Vec::new();
    let mut sorted = Vec::new();
    let column = match field.doc_values_type {
        DocValuesType::Numeric => {
            let mut readers = layers
                .iter()
                .map(|(m, d)| {
                    m.numeric_entry(number)
                        .map(|e| NumericReader::new(d, e))
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>>>()?;
            for doc in 0..max_doc {
                for r in &mut readers {
                    if let Some(v) = r.value(doc)? {
                        nums.push((doc, v));
                        break;
                    }
                }
            }
            DenseField::SparseNumeric(number, &nums)
        }
        DocValuesType::Binary => {
            let mut readers = layers
                .iter()
                .map(|(m, d)| {
                    m.binary_entry(number)
                        .map(|e| BinaryReader::new(d, e))
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>>>()?;
            for doc in 0..max_doc {
                for r in &mut readers {
                    if let Some(v) = r.value_ref(doc)? {
                        bins.push((doc, v.to_vec()));
                        break;
                    }
                }
            }
            DenseField::SparseBinary(number, &bins)
        }
        DocValuesType::SortedNumeric => {
            let mut readers = layers
                .iter()
                .map(|(m, d)| {
                    m.sorted_numeric_entry(number)
                        .map(|e| SortedNumericReader::new(d, e))
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>>>()?;
            let mut values = Vec::new();
            for doc in 0..max_doc {
                for r in &mut readers {
                    r.values(doc, &mut values)?;
                    if !values.is_empty() {
                        sorted.push((doc, std::mem::take(&mut values)));
                        break;
                    }
                }
            }
            DenseField::SparseSortedNumeric(number, &sorted)
        }
        _ => return Err(invalid()),
    };
    let (dvm, dvd, _) = doc_values::write_dense_fields(&[column], max_doc, id, &suffix)?;
    let (_, meta) = doc_values::parse_meta(&dvm, id, &suffix, &only)?;
    Ok(Some((meta, Input::Owned(dvd))))
}
