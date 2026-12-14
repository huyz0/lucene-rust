use lucene_faiss::{model, read_index, Index, SearchParams, Similarity};
const ROWS: [f32; 8] = [1., 2., 3., 4., 4., 2., 1., 3.];

#[test]
fn faiss_templates_are_reused_even_for_two_vectors() {
    for (name, factory) in [
        ("flat", "IVF4,Flat"),
        ("ivfpq", "IVF4,PQ2x4"),
        ("graph", "HNSW8,PQ2"),
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../fixtures/data/faiss/model_{name}"));
        let blob = std::fs::read(path.with_extension("idx")).unwrap();
        let factory = format!("IDMap,{factory}");
        let field = model::populate(
            &blob,
            &factory,
            "",
            Similarity::Euclidean,
            4,
            &ROWS,
            &[4, 19],
        )
        .unwrap();
        let Index::IdMap { sub, ids } = field.index() else {
            panic!()
        };
        assert_eq!(ids, &[4, 19]);
        if name != "graph" {
            let bytes =
                std::fs::read(path.with_file_name(format!("model_{name}_two.idx"))).unwrap();
            assert_eq!(**sub, read_index(&bytes).unwrap());
        }
        assert_eq!(
            field
                .index()
                .search(&ROWS[..4], 1, &SearchParams::default(), None)
                .unwrap()[0]
                .0,
            4
        );
        assert!(
            model::populate(&blob, &factory, "", Similarity::Cosine, 4, &ROWS, &[4, 19]).is_err()
        );
        assert!(model::populate(
            &blob,
            "IDMap,IVF3,Flat",
            "",
            Similarity::Euclidean,
            4,
            &ROWS,
            &[4, 19]
        )
        .is_err());
    }
}

#[test]
fn training_does_not_insert_examples() {
    let rows: Vec<_> = (0..1200).map(|x| (x as f32).sin()).collect();
    for factory in ["IVF4,Flat", "IVF4,PQ2x4", "HNSW8,PQ2"] {
        let blob = model::train(factory, "", Similarity::Cosine, 4, rows.clone()).unwrap();
        assert_eq!(read_index(&blob).unwrap().ntotal(), 0);
        let field = model::populate(
            &blob,
            &format!("IDMap,{factory}"),
            "",
            Similarity::Cosine,
            4,
            &ROWS,
            &[3, 7],
        )
        .unwrap();
        assert_eq!(field.index().ntotal(), 2);
    }
    for factory in [
        "IVF3,Flat",
        "HNSW8",
        "Flat",
        "IVF1,PQ2x4",
        "IDMap,IVF2,Flat",
    ] {
        assert!(model::train(factory, "", Similarity::Euclidean, 4, ROWS.to_vec()).is_err());
    }
}
