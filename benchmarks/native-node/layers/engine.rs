//! Standalone reader benchmark. Reuses the release dependency artifacts of the plugin.
#![forbid(unsafe_code)]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;
use lucene_engine::{fetch, query_blob, reader_handle, reader_search};
use std::{
    fs,
    io::{self, BufRead},
    sync::Barrier,
    thread,
    time::{Duration, Instant},
};

fn main() {
    lucene_search::query_cache_budget::set_node_budget(0);
    let args: Vec<_> = std::env::args().collect();
    let path = &args[1];
    let dir = lucene_store::MmapDirectory::open(path.as_str());
    let gen = i64::from_str_radix(args[2].strip_prefix("segments_").unwrap(), 36).unwrap();
    let infos = fs::read(format!("{}/{}", path, args[2])).unwrap();
    let h = reader_handle::open_reader(path, &dir, &infos, gen, None, &[65536], None, &[]).unwrap();
    let expected: Vec<_> = (0..100)
        .map(|i| fs::read(format!("doc-{i}")).unwrap())
        .collect();
    for i in 0..100 {
        let blob = fetch::document_blob(&h, 0, i).unwrap();
        let source = &expected[i as usize];
        assert!(blob.windows(source.len()).any(|s| s == source));
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let shape = fields.next().unwrap();
        let n = fields.next().unwrap().parse::<usize>().unwrap();
        let ms = fields.next().unwrap().parse::<u64>().unwrap();
        let k = if shape == "count" { 0 } else { 100 };
        let q = query_blob::decode_query(&fs::read(format!("{shape}.blob")).unwrap()).unwrap();
        let operation = || {
            let (docs, count, lower) = reader_search::search(&h, &q, k, i64::MAX, None).unwrap();
            assert!(!lower && count == if k == 0 { 4680 } else { 65536 } && docs.len() == k);
            for (i, d) in docs.iter().enumerate() {
                assert_eq!(d.doc_id, i as i32);
                let buf = fetch::document_blob(&h, 0, d.doc_id).unwrap();
                assert!(std::hint::black_box(buf).len() >= expected[i].len());
            }
        };
        let barrier = Barrier::new(n + 1);
        let now = std::sync::OnceLock::new();
        let (elapsed, mut times) = thread::scope(|s| {
            let joins: Vec<_> = (0..n)
                .map(|_| {
                    s.spawn(|| {
                        let mut times = Vec::with_capacity(2_000_000 / n);
                        let warm = Instant::now();
                        while warm.elapsed() < Duration::from_millis(600) {
                            operation();
                        }
                        barrier.wait();
                        barrier.wait();
                        let deadline = *now.get().unwrap() + Duration::from_millis(ms);
                        loop {
                            let before = Instant::now();
                            operation();
                            let end = Instant::now();
                            times.push((end - before).as_nanos() as u64);
                            if end >= deadline {
                                return (end, times);
                            }
                        }
                    })
                })
                .collect();
            barrier.wait();
            let start = Instant::now();
            now.set(start).unwrap();
            barrier.wait();
            let mut last = start;
            let mut times = Vec::new();
            for j in joins {
                let (end, batch) = j.join().unwrap();
                last = last.max(end);
                times.extend(batch);
            }
            ((last - start).as_nanos(), times)
        });
        times.sort_unstable();
        let len = times.len();
        let p = |q: usize| times[(len * q - 1) / 100];
        println!(
            "ROW {len},{elapsed},-1,{},{},{},{}",
            times.iter().sum::<u64>(),
            p(50),
            p(95),
            p(99)
        );
    }
}
