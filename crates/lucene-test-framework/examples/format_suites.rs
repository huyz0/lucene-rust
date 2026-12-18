//! H5's and h6's acceptance run: each format suite's
//! `addRandomFields` (postings, stored fields, term vectors, doc values,
//! segment infos, field infos, compound, norms, points, float and byte
//! KNN vectors) fills a fresh
//! `FsDirectory` per seed through a `RandomIndexWriter` under a random
//! `newIndexWriterConfig`, with deletes, commits and sometimes a forced
//! merge. The closed index must pass this port's `CheckIndex`, and real
//! Lucene's with `--java-cp` (`org.apache.lucene.index.CheckIndex`, which
//! decodes every posting, stored document, term vector, doc value, norm
//! point and vector, and every deleted document's `.liv`),
//! having opened every segment the port wrote.
//!
//! Each run creates its own child of --dir and retains a failed index for replay.
//! Usage: `format_suites [--seeds A..B | --seed N] [--java-cp CP] [--dir DIR]`.

use std::path::Path;
use std::time::Instant;

use lucene_codecs::field_infos::{VectorEncoding, VectorSimilarityFunction};
use lucene_index::buffered_updates::Term;
use lucene_index::document::{Document, Store, StringField};
use lucene_store::FsDirectory;
use lucene_test_framework::index::base_compound_format::CompoundSuite;
use lucene_test_framework::index::base_field_info_format::FieldInfoSuite;
use lucene_test_framework::index::base_index_file_format::{new_riw, IndexFileFormatSuite};
use lucene_test_framework::index::base_knn_vectors_format::KnnVectorsSuite;
use lucene_test_framework::index::base_norms_format::NormsSuite;
use lucene_test_framework::index::base_points_format::PointsSuite;
use lucene_test_framework::index::base_postings_format::PostingsSuite;
use lucene_test_framework::index::base_segment_info_format::SegmentInfoSuite;
use lucene_test_framework::index::base_stored_fields_format::StoredFieldsSuite;
use lucene_test_framework::index::base_term_vectors_format::TermVectorsSuite;
use lucene_test_framework::index::legacy_base_doc_values_format::DocValuesSuite;
use lucene_test_framework::util::lucene_test_case::LuceneTestCase;
mod workload;
use workload::check;

const SUITES: [(&str, &dyn IndexFileFormatSuite); 11] = [
    ("postings", &PostingsSuite),
    ("stored fields", &StoredFieldsSuite),
    ("term vectors", &TermVectorsSuite),
    ("doc values", &DocValuesSuite),
    ("segment infos", &SegmentInfoSuite),
    ("field infos", &FieldInfoSuite),
    ("compound", &CompoundSuite),
    ("norms", &NormsSuite),
    ("points", &PointsSuite),
    (
        "float vectors",
        &KnnVectorsSuite {
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Cosine,
        },
    ),
    (
        "byte vectors",
        &KnnVectorsSuite {
            encoding: VectorEncoding::Byte,
            similarity: VectorSimilarityFunction::Euclidean,
        },
    ),
];

/// One suite's index for `seed`: documents, deletes, commits, maybe a
/// forced merge; then the checks. The segments checked.
fn round(
    suite: &dyn IndexFileFormatSuite,
    name: &str,
    seed: i64,
    base: &Path,
    java_cp: Option<&str>,
) -> Result<usize, String> {
    let path = base.join(format!("{}-{seed}", name.replace(' ', "-")));
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    let dir = FsDirectory::open(&path);
    let mut t = LuceneTestCase::with_config(name, seed, false, 1);
    {
        let mut w = new_riw(&mut t, &dir);
        let num_docs = t.at_least(200);
        for i in 0..num_docs {
            let mut doc = Document::new();
            doc.add(StringField::new("id", i.to_string(), Store::No));
            suite.add_random_fields(&mut t, &mut doc);
            w.add_document(&doc).map_err(|e| e.to_string())?;
            if t.random().next_int_bounded(50) == 0 {
                w.commit().map_err(|e| e.to_string())?;
            }
            if t.random().next_int_bounded(10) == 0 {
                let victim = t.random().next_int_bounded(i + 1);
                w.delete_documents(Term::new("id", victim.to_string()))
                    .map_err(|e| e.to_string())?;
            }
        }
        if t.random().next_boolean() {
            w.force_merge(1).map_err(|e| e.to_string())?;
        }
        w.commit().map_err(|e| e.to_string())?;
        w.close().map_err(|e| e.to_string())?;
    }
    let segments = check(&dir, &path, java_cp)?;
    drop(dir);
    std::fs::remove_dir_all(&path).map_err(|e| format!("remove {}: {e}", path.display()))?;
    Ok(segments)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let (first, end): (i64, i64) = match (value("--seed"), value("--seeds")) {
        (Some(s), _) => {
            let s: i64 = s.parse().expect("--seed");
            (s, s + 1)
        }
        (None, Some(range)) => {
            let (a, b) = range.split_once("..").expect("--seeds A..B");
            (a.parse().expect("seed"), b.parse().expect("seed"))
        }
        (None, None) => (0, 30),
    };
    assert!(first < end, "--seeds A..B needs A < B");
    let java_cp = value("--java-cp");
    let base = workload::run_directory(value("--dir"), "format-suites");
    let started = Instant::now();
    let (mut indexes, mut segments) = (0usize, 0usize);
    for (name, suite) in SUITES {
        for seed in first..end {
            let result = workload::attempt(|| round(suite, name, seed, &base, java_cp));
            match result {
                Ok(n) => {
                    println!("{name} seed {seed}: ok -- {n} segment(s)");
                    indexes += 1;
                    segments += n;
                }
                Err(why) => {
                    println!(
                        "{}",
                        workload::failure_report(
                            &format!("{name} seed {seed}: FAIL -- {why}"),
                            &format!("format_suites --seed {seed}"),
                            java_cp,
                            &base,
                        )
                    );
                    std::process::exit(1);
                }
            }
        }
    }
    workload::finish(&base);
    println!(
        "format_suites: {indexes} index(es), {segments} segment(s) checked{} in {:.1}s",
        if java_cp.is_some() {
            " by Lucene too"
        } else {
            ""
        },
        started.elapsed().as_secs_f64()
    );
}
