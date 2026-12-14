//! Time single-query search on serialized Faiss indexes; see docs/benchmarks/faiss.md.
use lucene_faiss::{read_index, SearchParams};
use std::{hint::black_box, time::Instant};
fn main() {
    for path in std::env::args().skip(1) {
        let index = read_index(&std::fs::read(&path).unwrap()).unwrap();
        let params = SearchParams {
            nprobe: Some(8),
            ef_search: Some(64),
        };
        let queries: Vec<Vec<f32>> = (0usize..128)
            .map(|i| {
                (0..index.d())
                    .map(|j| {
                        (((i.wrapping_mul(131).wrapping_add(j.wrapping_mul(173))) % 307) as f32
                            / 153.)
                            - 1.
                    })
                    .collect()
            })
            .collect();
        for _ in 0..4 {
            let start = Instant::now();
            let mut sum = 0i64;
            for q in &queries {
                let hits = index.search(black_box(q), 10, &params, None).unwrap();
                sum = sum.wrapping_add(hits[0].0);
            }
            println!(
                "{path} {:.2} us/query, checksum {sum}",
                start.elapsed().as_secs_f64() * 1e6 / queries.len() as f64
            );
        }
    }
}
