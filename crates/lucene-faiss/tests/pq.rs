use lucene_faiss::{build_index, read_index, write_index, Metric, SearchParams};
#[test]
fn faiss_116_product_codes() {
    for case in ["graph", "lists", "ip"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../fixtures/data/faiss/pq_{case}"));
        let raw = std::fs::read(path.with_extension("idx")).unwrap();
        let index = read_index(&raw).unwrap();
        assert_eq!(write_index(&index), raw);
        let got = index
            .search(
                &[0., 0.2, 0.4, 0.6, 0.8, 1.],
                5,
                &SearchParams::default(),
                None,
            )
            .unwrap();
        let expected = std::fs::read_to_string(path.with_extension("txt")).unwrap();
        assert_eq!(got.len(), 5);
        for ((id, d), line) in got.iter().zip(expected.lines()) {
            let (i, s) = line.split_once(' ').unwrap();
            assert_eq!(*id, i.parse::<i64>().unwrap(), "{case}: {got:?}");
            assert!((d - s.parse::<f32>().unwrap()).abs() < 1e-4);
        }
        for n in [0, 4, 48, raw.len() / 2, raw.len() - 1] {
            assert!(read_index(&raw[..n]).is_err());
        }
    }
}
#[test]
fn builds_and_filters() {
    let x: Vec<_> = (0..300 * 6)
        .map(|i| ((i * 313 % 1009) as f32).sin())
        .collect();
    let ids: Vec<_> = (0..300).collect();
    for name in ["IDMap,HNSW8,PQ3", "IDMap,IVF4,PQ3x5", "IVF4,PQ3x8"] {
        let idx = build_index(name, "", Metric::L2, 6, &x, &ids).unwrap();
        let idx = read_index(&write_index(&idx)).unwrap();
        let hits = idx
            .search(
                &x[..6],
                5,
                &SearchParams {
                    nprobe: Some(4),
                    ef_search: Some(100),
                },
                Some(&|id| id % 2 == 0),
            )
            .unwrap();
        assert_eq!(hits.len(), 5);
        assert!(hits.iter().all(|(i, _)| i % 2 == 0));
    }
    assert!(build_index("IDMap,HNSW1,PQ1", "", Metric::L2, 6, &x, &ids).is_err());
    assert!(build_index("IVF4,PQ4", "", Metric::L2, 6, &x, &ids).is_err());
}

#[test]
// ARITH: the checked-in graph contains the full 69-byte PQ header.
#[allow(clippy::arithmetic_side_effects)]
fn malformed_codebooks_are_refused() {
    let graph = include_bytes!("../../../fixtures/data/faiss/pq_graph.idx");
    let at = graph.windows(4).position(|x| x == b"IxPq").unwrap();
    for offset in [37, 45, 53, 61] {
        let mut bytes = graph.to_vec();
        bytes[at + offset..at + offset + 8].fill(0);
        assert!(read_index(&bytes).is_err());
    }
    let lists = include_bytes!("../../../fixtures/data/faiss/pq_lists.idx");
    let mut bytes = lists.to_vec();
    // The IVF header counts the same rows as the inverted lists.
    bytes[8] = 1;
    assert!(read_index(&bytes).is_err());
}

#[test]
fn a_graph_scores_neighbours_beyond_the_first_batch() {
    use lucene_faiss::Index;
    let rows: Vec<_> = (0..80).map(|i| i as f32).collect();
    let ids: Vec<_> = (0..80).collect();
    let mut index = build_index("IDMap,HNSW40,PQ1x4", "", Metric::L2, 1, &rows, &ids).unwrap();
    let Index::IdMap { sub, .. } = &mut index else {
        panic!()
    };
    let Index::HnswPq { hnsw, .. } = sub.as_mut() else {
        panic!()
    };
    hnsw.entry_point = 0;
    hnsw.max_level = 0;
    hnsw.neighbors.fill(-1);
    for (slot, id) in hnsw.neighbors.iter_mut().zip(1..80) {
        *slot = id;
    }
    let index = read_index(&write_index(&index)).unwrap();
    let hits = index
        .search(&[79.0], 1, &SearchParams::default(), Some(&|id| id == 79))
        .unwrap();
    assert_eq!(hits[0].0, 79);
    let mut malformed = index;
    let Index::IdMap { sub, .. } = &mut malformed else {
        panic!()
    };
    let Index::HnswPq { hnsw, .. } = sub.as_mut() else {
        panic!()
    };
    hnsw.max_level = i32::MAX;
    assert!(read_index(&write_index(&malformed)).is_err());
}
