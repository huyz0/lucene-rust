#![allow(clippy::arithmetic_side_effects)]
//! Searches over Faiss's own files return what Faiss itself returned for the
//! same queries (`scripts/gen-faiss-fixtures.py`), with and without a filter.

use lucene_faiss::{read_index, SearchParams};
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/faiss")
}

fn floats(path: PathBuf) -> Vec<f32> {
    std::fs::read(path)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

struct Case {
    name: String,
    factory: String,
    param: String,
}

fn cases() -> Vec<Case> {
    std::fs::read_to_string(dir().join("manifest.tsv"))
        .unwrap()
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Case {
                name: f[0].into(),
                factory: f[1].into(),
                param: f.get(6).copied().unwrap_or("").into(),
            }
        })
        .collect()
}

fn params(param: &str) -> SearchParams {
    let mut p = SearchParams::default();
    if let Some(v) = param.strip_prefix("efSearch=") {
        p.ef_search = Some(v.parse().unwrap());
    }
    if let Some(v) = param.strip_prefix("nprobe=") {
        p.nprobe = Some(v.parse().unwrap());
    }
    p
}

#[test]
fn searches_match_faiss_ranks_and_distances() {
    const D: usize = 24;
    for case in cases() {
        let index =
            read_index(&std::fs::read(dir().join(format!("{}.idx", case.name))).unwrap()).unwrap();
        let queries = floats(dir().join(format!("{}.queries", case.name)));
        let params = params(&case.param);
        let mut checked = 0;
        for line in std::fs::read_to_string(dir().join(format!("{}.expected", case.name)))
            .unwrap()
            .lines()
        {
            let f: Vec<&str> = line.split('\t').collect();
            let qi: usize = f[1].parse().unwrap();
            let q = &queries[qi * D..(qi + 1) * D];
            let even = |id: i64| id % 2 == 0;
            let filter: Option<&dyn Fn(i64) -> bool> = (f[0] == "filtered").then_some(&even);
            let got = index.search(q, 10, &params, filter).unwrap();
            let want: Vec<(i64, f32)> = f[2..]
                .iter()
                .map(|c| {
                    let (id, bits) = c.split_once(':').unwrap();
                    (
                        id.parse().unwrap(),
                        f32::from_bits(u32::from_str_radix(bits, 16).unwrap()),
                    )
                })
                .collect();
            let ids: Vec<i64> = got.iter().map(|g| g.0).collect();
            let want_ids: Vec<i64> = want.iter().map(|w| w.0).collect();
            assert_eq!(ids, want_ids, "{} {} query {qi}", case.name, f[0]);
            for (g, w) in got.iter().zip(&want) {
                let tol = 1e-4 * w.1.abs().max(1.0);
                assert!(
                    (g.1 - w.1).abs() <= tol,
                    "{} q{qi}: {} vs {}",
                    case.name,
                    g.1,
                    w.1
                );
            }
            checked += 1;
        }
        assert!(checked >= 20, "{} checked {checked}", case.name);
        assert!(!case.factory.is_empty());
    }
}

#[test]
fn range_searches_match_faiss() {
    const D: usize = 24;
    let mut checked = 0;
    for case in cases() {
        let Ok(expected) = std::fs::read_to_string(dir().join(format!("{}.range", case.name)))
        else {
            continue;
        };
        let index =
            read_index(&std::fs::read(dir().join(format!("{}.idx", case.name))).unwrap()).unwrap();
        let queries = floats(dir().join(format!("{}.queries", case.name)));
        let params = params(&case.param);
        let ip = index.metric() == lucene_faiss::Metric::InnerProduct;
        for line in expected.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let qi: usize = f[1].parse().unwrap();
            let q = &queries[qi * D..(qi + 1) * D];
            let radius = f32::from_bits(u32::from_str_radix(f[2], 16).unwrap());
            // `RangeSearchBlockResultHandler`: strictly inside the radius.
            let within = move |d: f32| if ip { d > radius } else { d < radius };
            let even = |id: i64| id % 2 == 0;
            let filter: Option<&dyn Fn(i64) -> bool> = (f[0] == "filtered").then_some(&even);
            let mut got = index
                .range_search(q, &within, &params, filter)
                .unwrap()
                .unwrap();
            got.sort_by_key(|g| g.0);
            let want: Vec<(i64, f32)> = f[3..]
                .iter()
                .map(|c| {
                    let (id, bits) = c.split_once(':').unwrap();
                    (
                        id.parse().unwrap(),
                        f32::from_bits(u32::from_str_radix(bits, 16).unwrap()),
                    )
                })
                .collect();
            let ids: Vec<i64> = got.iter().map(|g| g.0).collect();
            let want_ids: Vec<i64> = want.iter().map(|w| w.0).collect();
            assert_eq!(ids, want_ids, "{} {} query {qi}", case.name, f[0]);
            for (g, w) in got.iter().zip(&want) {
                assert!((g.1 - w.1).abs() <= 1e-4 * w.1.abs().max(1.0));
            }
            checked += 1;
        }
    }
    assert!(checked >= 80, "checked {checked}");
}

#[test]
fn range_search_covers_only_hnsw_over_vectors() {
    let index = read_index(&std::fs::read(dir().join("ivf_idmap_l2.idx")).unwrap()).unwrap();
    let q = vec![0.0; 24];
    let all = |_: f32| true;
    assert!(index
        .range_search(&q, &all, &SearchParams::default(), None)
        .unwrap()
        .is_none());
    assert!(index
        .range_search(&q[..3], &all, &SearchParams::default(), None)
        .is_err());
}
