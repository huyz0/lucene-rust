//! Reads a segment's vector codec files off its file names, moved out of `index_writer` unchanged.

use super::*;

/// The codec suffixes of every current-format `PerFieldKnnVectorsFormat`
/// instance a segment holds, read off its `.vemf` files
/// (`_0_Lucene99HnswVectorsFormat_1.vemf` -> `Lucene99HnswVectorsFormat_1`),
/// in file-name order: `Lucene99HnswVectorsFormat`,
/// `Lucene104HnswScalarQuantizedVectorsFormat` and
/// `Lucene104ScalarQuantizedVectorsFormat` instances.
pub(crate) fn current_vector_suffixes(seg_files: &[String], segment_name: &str) -> Vec<String> {
    let prefix = format!("{segment_name}_");
    let mut out: Vec<String> = seg_files
        .iter()
        .filter_map(|f| {
            let stem = f.strip_suffix(".vemf")?;
            if stem == segment_name {
                // The format itself, not per-field (`ConfigurableMCodec`).
                return Some(String::new());
            }
            let suffix = stem.strip_prefix(&prefix)?;
            let (format, n) = suffix.rsplit_once('_')?;
            // A current format, or a registered wrapper of one (`Asserting`).
            (per_field_knn_vectors::for_name(format).is_some() && n.parse::<u32>().is_ok())
                .then(|| suffix.to_string())
        })
        .collect();
    out.sort();
    out
}

/// The retired 9.0-9.8 HNSW format a segment's vectors were written with,
/// and the codec suffix of its files, read off its `.vem` name
/// (`_0_lucene92HnswVectorsFormat_0.vem` -> `lucene92HnswVectorsFormat`,
/// `lucene92HnswVectorsFormat_0`); `None` for a current-format segment (it
/// has a `.vemf`) or one without vectors.
pub(super) fn retired_vector_files(
    seg_files: &[String],
    segment_name: &str,
) -> Option<(RetiredHnswFormat, String)> {
    let prefix = format!("{segment_name}_");
    seg_files.iter().find_map(|f| {
        let suffix = f.strip_suffix(".vem")?.strip_prefix(&prefix)?;
        let (format, _) = suffix.rsplit_once('_')?;
        Some((RetiredHnswFormat::for_name(format)?, suffix.to_string()))
    })
}

/// Every per-field group a retired quantized vector format wrote in a
/// segment, with its codec suffix, read off the quantized metadata files
/// (`_0_Lucene99HnswScalarQuantizedVectorsFormat_0.vemq` ->
/// `Lucene99HnswScalarQuantizedVectorsFormat`,
/// `Lucene99HnswScalarQuantizedVectorsFormat_0`), in file-name order.
pub(super) fn quantized_vector_files(
    seg_files: &[String],
    segment_name: &str,
) -> Vec<(QuantizedFormat, String)> {
    let prefix = format!("{segment_name}_");
    let mut out: Vec<(QuantizedFormat, String)> = seg_files
        .iter()
        .filter_map(|f| {
            let stem = f
                .strip_suffix(".vemq")
                .or_else(|| f.strip_suffix(".vemb"))?;
            let suffix = stem.strip_prefix(&prefix)?;
            let (format, _) = suffix.rsplit_once('_')?;
            Some((QuantizedFormat::for_name(format)?, suffix.to_string()))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}
