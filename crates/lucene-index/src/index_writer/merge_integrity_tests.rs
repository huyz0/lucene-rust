// Test arithmetic on small constants; see docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

//! A merge writes what it reads under checksums of its own, so it has to
//! verify every source file it reads first: one damaged byte copied into a
//! merged segment passes every later check.

use std::collections::BTreeSet;
use std::path::Path;

use lucene_codecs::field_infos::{
    DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions, VectorEncoding,
    VectorSimilarityFunction,
};
use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_store::codec_util::FOOTER_LENGTH;
use lucene_store::FsDirectory;
use lucene_util::quantization::ScalarEncoding;
use lucene_util::test_support::TempDir;

use super::*;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

const DIMS: usize = 8;
/// Above `HNSW_GRAPH_THRESHOLD` for the graph fields to have a graph.
const DOCS: usize = 300;

fn open(dir: &FsDirectory) -> IndexWriter<'_> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    w.set_merge_policy(None);
    w
}

/// Two committed segments with every per-document format a merge copies:
/// doc values (dense and sparse), norms, points and vectors with a graph,
/// with scalar-quantized codes and with clusters.
fn write_two_segments(dir: &FsDirectory) {
    let mut w = open(dir);
    let dv = |name: &str, ty| {
        FieldInfo::new(name, 0).with_doc_values(ty, DocValuesSkipIndexType::None, -1)
    };
    let vector = |name: &str| {
        FieldInfo::new(name, 0).with_vectors(
            DIMS as i32,
            VectorEncoding::Float32,
            VectorSimilarityFunction::Euclidean,
        )
    };
    let body = w
        .register_field(FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqs))
        .unwrap();
    let num = w.register_field(dv("num", DocValuesType::Numeric)).unwrap();
    let sparse = w
        .register_field(dv("sparse", DocValuesType::Numeric))
        .unwrap();
    let point = w
        .register_field(FieldInfo::new("point", 0).with_points(1, 1, 8))
        .unwrap();
    for (name, format) in [
        (
            "graph",
            KnnVectorsFormat::Hnsw {
                max_conn: 16,
                beam_width: 100,
            },
        ),
        (
            "codes",
            KnnVectorsFormat::ScalarQuantized {
                encoding: ScalarEncoding::SevenBit,
            },
        ),
        (
            "clusters",
            KnnVectorsFormat::Ivf {
                target_cluster_size: 64,
                rerank_encoding: 0,
                quantizer: 0,
                product: None,
            },
        ),
    ] {
        w.register_field(vector(name)).unwrap();
        w.set_knn_vectors_format_for_field(name, format);
    }
    for segment in 0..2 {
        for i in 0..DOCS {
            let n = segment * DOCS + i;
            let mut doc_values = vec![StoredField {
                field_number: num,
                value: FieldValue::Long(n as i64),
            }];
            if i % 7 == 0 {
                doc_values.push(StoredField {
                    field_number: sparse,
                    value: FieldValue::Long(n as i64),
                });
            }
            let doc = ExplicitDocument {
                stored: Vec::new(),
                fields: ExplicitFields {
                    inverted: vec![InvertedField {
                        field_number: body,
                        terms: vec![InvertedTerm {
                            term: b"common".to_vec(),
                            freq: 1,
                            positions: Vec::new(),
                            offsets: Vec::new(),
                            payloads: Vec::new(),
                        }]
                        .into(),
                        norm: Some(1 + (n % 5) as i64),
                    }],
                    doc_values,
                    points: vec![StoredField {
                        field_number: point,
                        value: FieldValue::Binary((n as u64).to_be_bytes().to_vec()),
                    }],
                    ..ExplicitFields::default()
                },
            };
            let values: Vec<f32> = (0..DIMS).map(|d| ((n * 31 + d * 7) % 97) as f32).collect();
            let vectors = ["graph", "codes", "clusters"]
                .map(|name| DocumentVector::float32(name, values.clone()));
            w.add_explicit_documents_with_vectors(None, vec![doc], vec![vectors.to_vec()])
                .unwrap();
        }
        w.commit().unwrap();
    }
}

/// The files of segment `_0`, as (name, extension).
fn first_segment(dir: &FsDirectory) -> Vec<(String, String)> {
    dir.list_all()
        .unwrap()
        .into_iter()
        .filter(|f| f.starts_with("_0.") || f.starts_with("_0_"))
        .map(|f| {
            let ext = f.rsplit_once('.').unwrap().1.to_string();
            (f, ext)
        })
        .collect()
}

fn copy_index(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
    }
}

/// What a forced merge of the index at `path` does.
fn force_merge(path: &Path) -> Result<()> {
    let dir = FsDirectory::open(path);
    let mut w = open(&dir);
    w.force_merge(1)
}

#[test]
fn a_merge_refuses_a_source_file_whose_checksum_is_wrong() {
    let template = TempDir::new("merge-integrity");
    let dir = FsDirectory::open(&template);
    write_two_segments(&dir);
    let files = first_segment(&dir);

    let intact = TempDir::new("merge-integrity-intact");
    copy_index(template.path(), intact.path());
    force_merge(intact.path()).unwrap();

    let mut damaged = BTreeSet::new();
    for (name, ext) in &files {
        // Read by the merge as data; the metadata beside each is parsed whole
        // with its checksum, and `.dvs` is rebuilt rather than read.
        if ![
            "dvd", "dvp", "nvd", "kdi", "kdd", "vec", "vex", "veq", "ivp", "ivv", "fdt",
        ]
        .contains(&ext.as_str())
        {
            continue;
        }
        let copy = TempDir::new("merge-integrity-damaged");
        copy_index(template.path(), copy.path());
        let path = copy.path().join(name);
        let mut bytes = std::fs::read(&path).unwrap();
        // The last payload byte: the header and the footer's shape stay valid.
        let at = bytes.len() - FOOTER_LENGTH - 1;
        bytes[at] ^= 1;
        std::fs::write(&path, bytes).unwrap();
        assert!(
            force_merge(copy.path()).is_err(),
            "a merge copied a damaged {name}"
        );
        damaged.insert(ext.as_str());
    }
    for ext in [
        "dvd", "nvd", "kdi", "kdd", "vec", "vex", "veq", "ivp", "ivv",
    ] {
        assert!(damaged.contains(ext), "no source has a .{ext}: {files:?}");
    }
}

/// Another segment's data file has a valid checksum but not this segment's
/// id: `Lucene90NormsProducer` and `Lucene90DocValuesProducer` refuse it.
#[test]
fn a_merge_refuses_another_segments_norms_and_doc_values() {
    let template = TempDir::new("merge-foreign");
    let dir = FsDirectory::open(&template);
    write_two_segments(&dir);
    for ext in ["nvd", "dvd"] {
        let name = first_segment(&dir)
            .into_iter()
            .find(|(_, e)| e == ext)
            .unwrap()
            .0;
        let copy = TempDir::new("merge-foreign-copy");
        copy_index(template.path(), copy.path());
        let other = name.replacen("_0", "_1", 1);
        std::fs::copy(copy.path().join(other), copy.path().join(&name)).unwrap();
        assert!(
            force_merge(copy.path()).is_err(),
            "a merge read another segment's {name}"
        );
    }
}
