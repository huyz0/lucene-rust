//! The Faiss index files of a [`KnnVectorsFormat::Faiss`] instance
//! (`.faissm`, `.faissd`; `lucene-faiss`), written beside the instance's raw
//! vectors at flush and rebuilt over the merged vectors at a merge. The files
//! are Lucene's sandbox `FaissKnnVectorsFormat` ones, so a field's raw
//! vectors stay readable as `Lucene99FlatVectorsFormat`'s.
//!
//! Only `FLOAT32` fields get an index. A field with no vectors, or with
//! fewer than [`MIN_VECTORS`], is searched exhaustively like a graph format's
//! field below its graph threshold.

use std::collections::HashMap;

use lucene_store::data_output::DataOutput;

use lucene_codecs::field_infos::VectorSimilarityFunction;
use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
use lucene_faiss::codec::{read_segment, FaissFilesWriter};
use lucene_faiss::{FaissField, Similarity};
use lucene_store::codec_util::ID_LENGTH;

type Result<T> = std::result::Result<T, lucene_faiss::Error>;

/// Trains the empty Faiss index returned by the k-NN model API.
///
/// # Errors
/// An unsupported space, invalid shape or insufficient training data.
pub fn train_template(
    factory: &str,
    params: &str,
    space: &str,
    d: usize,
    rows: Vec<f32>,
) -> Result<Vec<u8>> {
    let sim = match space {
        "l2" => Similarity::Euclidean,
        "innerproduct" => Similarity::MaximumInnerProduct,
        "cosinesimil" => Similarity::Cosine,
        _ => {
            return Err(lucene_faiss::Error::Invalid(
                "invalid training space".into(),
            ))
        }
    };
    lucene_faiss::model::train(factory, params, sim, d, rows)
}

/// The files' extensions: metadata, data.
pub const EXTENSIONS: [&str; 2] = [
    lucene_faiss::codec::META_EXTENSION,
    lucene_faiss::codec::DATA_EXTENSION,
];

/// Fewer vectors than this are searched exhaustively: an index over a handful
/// of vectors is slower than the scan and Faiss trains `IVF` on at least as
/// many vectors as lists.
pub const MIN_VECTORS: usize = 16;

/// An instance's files by extension.
pub(crate) type Files = Vec<(&'static str, Vec<u8>)>;

/// One float field of a Faiss instance.
pub(crate) struct FaissBuildField<'a> {
    pub number: i32,
    pub name: &'a str,
    pub template: Option<&'a str>,
    pub similarity: VectorSimilarityFunction,
    pub dimension: usize,
    pub docs: &'a [i32],
    pub vectors: &'a [f32],
}

/// A pinned copy keeps merges independent of model-index availability.
pub(crate) fn template(field: &lucene_codecs::field_infos::FieldInfo) -> Option<&str> {
    field
        .attributes
        .iter()
        .find(|(k, _)| k == "accelerated.faiss_template")
        .map(|(_, v)| v.as_str())
}

/// The similarity Faiss answers for Lucene's.
pub fn similarity(function: VectorSimilarityFunction) -> Similarity {
    match function {
        VectorSimilarityFunction::Euclidean => Similarity::Euclidean,
        VectorSimilarityFunction::DotProduct => Similarity::DotProduct,
        VectorSimilarityFunction::Cosine => Similarity::Cosine,
        VectorSimilarityFunction::MaximumInnerProduct => Similarity::MaximumInnerProduct,
    }
}

/// The factory string and index parameters of a format.
fn description(ivf: bool, param: i32, beam_width: i32) -> (String, String) {
    if ivf {
        (format!("IDMap,IVF{param},Flat"), String::new())
    } else {
        (
            format!("IDMap,HNSW{param}"),
            format!("efConstruction={beam_width}"),
        )
    }
}

/// Builds and writes the files of a [`KnnVectorsFormat::Faiss`] instance's
/// fields: `None` for another format, or when no field is large enough for an
/// index.
///
/// # Errors
/// Vectors Faiss refuses (a dimension of 0, a count that does not match the
/// documents).
pub(crate) fn write(
    format: KnnVectorsFormat,
    fields: &[FaissBuildField<'_>],
    segment_id: &[u8; ID_LENGTH],
    suffix: &str,
) -> Result<Option<Files>> {
    if format.faiss_params().is_none() || format.faiss_is_stock() {
        return Ok(None);
    }
    let mut writer = FaissFilesWriter::new(*segment_id, suffix);
    let mut any = false;
    for field in fields.iter().filter(|f| indexed(format, f)) {
        writer.add_field(field.number, build(format, field)?.index());
        any = true;
    }
    if !any {
        return Ok(None);
    }
    let (meta, data) = writer.finish();
    Ok(Some(vec![(EXTENSIONS[0], meta), (EXTENSIONS[1], data)]))
}

/// Whether `field` gets an index.
fn indexed(format: KnnVectorsFormat, field: &FaissBuildField<'_>) -> bool {
    if field.template.is_some() {
        return !field.docs.is_empty();
    }
    // A PQ book needs one training row per label. Until a merge supplies
    // enough rows, search the segment's retained raw vectors exactly.
    let required = format.faiss_encoder().map_or(0, |(_, bits)| {
        1usize.checked_shl(u32::from(bits)).unwrap_or(usize::MAX)
    });
    field.dimension > 0 && field.docs.len() >= MIN_VECTORS.max(required)
}

/// The Faiss index over `field`'s vectors.
fn build(format: KnnVectorsFormat, field: &FaissBuildField<'_>) -> Result<FaissField> {
    let Some((ivf, param, beam_width)) = format.faiss_params() else {
        return Err(lucene_faiss::Error::Invalid(
            "not a faiss format".to_string(),
        ));
    };
    let (mut factory, mut params) = description(ivf, param, beam_width);
    if let Some(ef_search) = format.faiss_ef_search().filter(|_| !ivf) {
        params = format!("{params},efSearch={ef_search}");
    }
    if let Some((m, bits)) = format.faiss_encoder() {
        factory = format!("{},PQ{m}x{bits}", factory.trim_end_matches(",Flat"));
    }
    if let Some(template) = field.template {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(template)
            .map_err(|_| lucene_faiss::Error::Invalid("invalid Faiss model encoding".into()))?;
        return lucene_faiss::model::populate(
            &bytes,
            &factory,
            &params,
            similarity(field.similarity),
            field.dimension,
            field.vectors,
            field.docs,
        );
    }
    FaissField::build(
        similarity(field.similarity),
        field.dimension,
        field.vectors,
        field.docs,
        Some(&factory),
        Some(&params),
        usize::try_from(param).unwrap_or(0),
        usize::try_from(beam_width).unwrap_or(0),
    )
}

/// Whether a stock-layout field of `count` vectors gets its `.faiss` file
/// under the writer's build threshold
/// ([`crate::index_writer::IndexWriter::set_stock_faiss_build_threshold`]):
/// the stock k-NN plugin skips the file when the threshold is negative or
/// above the count (`AbstractNativeEnginesKnnVectorsWriter
/// .shouldSkipBuildingVectorDataStructure`). [`MIN_VECTORS`] still applies.
fn stock_build(threshold: i32, count: usize) -> bool {
    usize::try_from(threshold).is_ok_and(|threshold| count >= threshold)
}

/// Writes the stock k-NN plugin's index files of a stock-layout
/// [`KnnVectorsFormat::Faiss`] instance into `dir`: for each indexed field
/// of at least `threshold` vectors ([`stock_build`]),
/// `<segment>_<version>_<field>.faiss`, the bytes `faiss::write_index`
/// produces followed by a Lucene footer. Returns the files' names; none for
/// another format.
///
/// # Errors
/// Vectors Faiss refuses, or a directory that cannot be written.
pub(crate) fn write_stock(
    dir: &dyn lucene_store::Directory,
    segment_name: &str,
    format: KnnVectorsFormat,
    fields: &[FaissBuildField<'_>],
    threshold: i32,
) -> Result<Vec<String>> {
    if !format.faiss_is_stock() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    let built =
        |f: &&FaissBuildField<'_>| indexed(format, f) && stock_build(threshold, f.docs.len());
    for field in fields.iter().filter(built) {
        let mut bytes = lucene_faiss::write_index(build(format, field)?.index());
        lucene_store::codec_util::write_footer(&mut bytes);
        let name = format!(
            "{segment_name}_{}_{}.faiss",
            lucene_codecs::per_field_knn_vectors::STOCK_FAISS_VERSION,
            field.name
        );
        let mut out = dir
            .create_output(&name)
            .map_err(lucene_faiss::Error::from)?;
        out.write_bytes(&bytes);
        out.close().map_err(lucene_faiss::Error::from)?;
        names.push(name);
    }
    Ok(names)
}

/// An instance's fields, read from its `.faissm` and `.faissd`.
#[derive(Debug)]
pub struct FaissReader {
    fields: HashMap<i32, FaissField>,
    /// Read from the stock k-NN plugin's per-field files.
    stock: bool,
}

impl FaissReader {
    /// Reads and checks both files.
    ///
    /// # Errors
    /// A header, footer or checksum mismatch, or an index that does not
    /// decode.
    pub fn open(
        meta: &[u8],
        data: &[u8],
        segment_id: &[u8; ID_LENGTH],
        suffix: &str,
        similarities: &dyn Fn(i32) -> Option<VectorSimilarityFunction>,
    ) -> Result<Self> {
        let segment = read_segment(meta, data, segment_id, suffix)?;
        let mut fields = HashMap::new();
        for (number, index) in segment.fields {
            let Some(function) = similarities(number) else {
                continue;
            };
            fields.insert(number, FaissField::from_index(similarity(function), index)?);
        }
        Ok(FaissReader {
            fields,
            stock: false,
        })
    }

    /// Reads the per-field index files the stock k-NN plugin writes (`NativeEngines990KnnVectorsFormat`:
    /// one `<segment>_<version>_<field>.faiss` file per field, the bytes `faiss::write_index` wrote
    /// followed by a Lucene footer). `files` pairs each field's number with its file's bytes.
    ///
    /// # Errors
    /// A footer or checksum mismatch, or an index that does not decode.
    pub fn from_stock_files(
        files: &[(i32, &[u8])],
        similarities: &dyn Fn(i32) -> Option<VectorSimilarityFunction>,
    ) -> Result<Self> {
        let mut fields = HashMap::new();
        for (number, bytes) in files {
            let Some(function) = similarities(*number) else {
                continue;
            };
            let payload_end = bytes
                .len()
                .saturating_sub(lucene_store::codec_util::FOOTER_LENGTH);
            lucene_store::codec_util::check_whole_file_footer(bytes, payload_end)
                .map_err(lucene_faiss::Error::from)?;
            let index = lucene_faiss::read_index(&bytes[..payload_end])?;
            fields.insert(
                *number,
                FaissField::from_index(similarity(function), index)?,
            );
        }
        Ok(FaissReader {
            fields,
            stock: true,
        })
    }

    /// Whether the indexes are the stock k-NN plugin's per-field files, whose
    /// reader walks an HNSW index with at least the `efSearch` it recorded
    /// (the field's `ef_search`) unless a query names its own.
    pub fn is_stock(&self) -> bool {
        self.stock
    }

    /// The field `number`'s index, `None` when the instance holds none.
    pub fn field(&self, number: i32) -> Option<&FaissField> {
        self.fields.get(&number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_faiss::SearchParams;

    fn fixture(name: &str) -> Vec<u8> {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/faiss");
        std::fs::read(root.join(name)).unwrap()
    }

    #[test]
    fn a_stock_file_needs_a_non_negative_threshold_the_field_reaches() {
        assert!(stock_build(0, 0));
        assert!(stock_build(16, 16));
        assert!(!stock_build(17, 16));
        assert!(!stock_build(-1, usize::MAX));
    }

    #[test]
    fn shared_codebooks_apply_below_the_local_training_threshold() {
        use base64::Engine;
        let encoded = base64::engine::general_purpose::STANDARD.encode(fixture("model_ivfpq.idx"));
        let info = lucene_codecs::field_infos::FieldInfo::new("emb", 0)
            .with_attributes(vec![("accelerated.faiss_template".into(), encoded)]);
        let field = FaissBuildField {
            number: 0,
            name: "emb",
            template: template(&info),
            similarity: VectorSimilarityFunction::Euclidean,
            dimension: 4,
            docs: &[1, 4],
            vectors: &[1., 2., 3., 4., 4., 2., 1., 3.],
        };
        let format = KnnVectorsFormat::faiss_pq(true, true, 4, 0, 2, 4).unwrap();
        assert!(indexed(format, &field));
        let trained = build(format, &field).unwrap();
        let lucene_faiss::Index::IdMap { sub, .. } = trained.index() else {
            panic!()
        };
        assert_eq!(
            **sub,
            lucene_faiss::read_index(&fixture("model_ivfpq_two.idx")).unwrap()
        );
        assert!(build(
            format,
            &FaissBuildField {
                template: Some("!"),
                ..field
            }
        )
        .is_err());
        for space in ["l2", "cosinesimil", "innerproduct"] {
            assert!(train_template("IVF1,Flat", "", space, 2, vec![1., 2.]).is_ok());
        }
        assert!(train_template("IVF1,Flat", "", "l1", 2, vec![1., 2.]).is_err());
    }

    /// A `.faiss` file the stock k-NN plugin wrote (HNSW, L2, 300 four-dimensional vectors, ids the doc
    /// ids): read through the stock-file path, every vector finds itself.
    #[test]
    fn a_stock_written_index_is_read_and_searched() {
        let file = fixture("stock_knn_hnsw_l2.faissc");
        let vectors: Vec<f32> = fixture("stock_knn_hnsw_l2.vectors")
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        let reader = FaissReader::from_stock_files(&[(3, &file[..])], &|n| {
            (n == 3).then_some(VectorSimilarityFunction::Euclidean)
        })
        .unwrap();
        assert!(reader.field(7).is_none());
        let field = reader.field(3).unwrap();
        let params = SearchParams {
            ef_search: Some(64),
            nprobe: None,
        };
        for doc in [0usize, 17, 150, 299] {
            let hits = field
                .search(&vectors[doc * 4..doc * 4 + 4], 1, &params, None)
                .unwrap();
            assert_eq!(hits[0].0, i32::try_from(doc).unwrap());
        }
    }

    #[test]
    fn a_stock_file_with_a_damaged_byte_is_refused() {
        let mut file = fixture("stock_knn_hnsw_l2.faissc");
        file[100] ^= 1;
        let result = FaissReader::from_stock_files(&[(0, &file[..])], &|_| {
            Some(VectorSimilarityFunction::Euclidean)
        });
        assert!(result.is_err());
    }

    #[test]
    fn a_stock_index_of_the_other_metric_is_refused() {
        let file = fixture("stock_knn_hnsw_l2.faissc");
        let result = FaissReader::from_stock_files(&[(0, &file[..])], &|_| {
            Some(VectorSimilarityFunction::DotProduct)
        });
        assert!(result.is_err());
    }
}
