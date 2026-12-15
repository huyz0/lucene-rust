//! Local shard benchmark paired with LocalSearch.java.
//! The fixture has one segment per shard and one stored binary JSON source per hit.
use lucene_codecs::stored_fields::{Result, StoredFieldVisitor, VisitStatus};
use lucene_search::collector::TotalHitsRelation;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::index_searcher::{IndexSearcher, SegmentNorms};
use lucene_search::query::{BooleanQuery, TermQuery};
use lucene_search::top_docs::{merge, TieBreaker, TopDocs};
use lucene_store::FsDirectory;
use std::hint::black_box;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

mod extended;
mod load;
mod request;
mod transport;
mod wire;

struct Drain;

impl Write for Drain {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(black_box(bytes).len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Source<'a, W>(&'a mut W);

impl<W: Write> StoredFieldVisitor for Source<'_, W> {
    fn needs_field(&mut self, _: i32) -> Result<VisitStatus> {
        Ok(VisitStatus::Yes)
    }

    fn binary_field(&mut self, _: i32, bytes: &[u8]) -> Result<()> {
        self.0.write_all(bytes).unwrap();
        Ok(())
    }
}

fn reduce(
    searchers: &[IndexSearcher<'_, '_>],
    query: &BooleanQuery,
    from: usize,
    size: usize,
) -> TopDocs {
    let mut shards = Vec::with_capacity(searchers.len());
    for (s, searcher) in searchers.iter().enumerate() {
        let mut top = searcher.search(query, from + size).unwrap();
        for hit in &mut top.score_docs {
            hit.shard_index = i32::try_from(s).unwrap();
        }
        shards.push(top);
    }
    merge(from, size, &shards, &TieBreaker::Default).unwrap()
}

fn search_to(
    readers: &[DirectoryReader],
    searchers: &[IndexSearcher<'_, '_>],
    query: &BooleanQuery,
    from: usize,
    size: usize,
    out: &mut impl Write,
) {
    serialize(readers, searchers, query, from, size, out);
    out.flush().unwrap();
}

fn serialize(
    readers: &[DirectoryReader],
    searchers: &[IndexSearcher<'_, '_>],
    query: &BooleanQuery,
    from: usize,
    size: usize,
    out: &mut impl Write,
) {
    let page = reduce(searchers, query, from, size);
    assert_eq!(page.total_hits.relation, TotalHitsRelation::EqualTo);
    let mut digits = itoa::Buffer::new();
    let mut scores = ryu::Buffer::new();
    out.write_all(b"{\"total\":").unwrap();
    out.write_all(digits.format(page.total_hits.value).as_bytes())
        .unwrap();
    out.write_all(b",\"hits\":[").unwrap();
    let mut runs: Vec<_> = readers
        .iter()
        .map(|r| r.segment_readers()[0].stored_run())
        .collect();
    for (i, hit) in page.score_docs.iter().enumerate() {
        if i != 0 {
            out.write_all(b",").unwrap();
        }
        let shard = usize::try_from(hit.shard_index).unwrap();
        out.write_all(b"{\"shard\":").unwrap();
        out.write_all(digits.format(shard).as_bytes()).unwrap();
        out.write_all(b",\"doc\":").unwrap();
        out.write_all(digits.format(hit.doc).as_bytes()).unwrap();
        out.write_all(b",\"score\":").unwrap();
        assert!(hit.score.is_finite());
        out.write_all(scores.format_finite(hit.score).as_bytes())
            .unwrap();
        out.write_all(b",\"_source\":").unwrap();
        assert!(runs[shard].visit(hit.doc, &mut Source(out)).unwrap());
        out.write_all(b"}").unwrap();
    }
    out.write_all(b"]}").unwrap();
}

fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let mode = std::env::args().nth(2);
    if mode.as_deref() == Some("load") {
        return load::run(&root);
    }
    if mode.as_deref() == Some("decode") {
        return wire::decode_bench(&root);
    }
    let shards = if matches!(mode.as_deref(), Some("wire" | "concurrent")) {
        8
    } else {
        64
    };
    let readers: Vec<_> = (0..shards)
        .map(|s| {
            let reader =
                DirectoryReader::open(&FsDirectory::open(root.join(s.to_string()))).unwrap();
            assert_eq!(reader.segment_readers().len(), 1);
            reader
        })
        .collect();
    let opened: Vec<_> = readers
        .iter()
        .map(|r| {
            let mut segments = r.open_segments().unwrap();
            segments.open_points().unwrap();
            segments
        })
        .collect();
    let segments: Vec<_> = opened
        .iter()
        .map(|o| {
            let mut segments = o.as_open_segments();
            for seg in &mut segments {
                seg.cache = None;
            }
            segments
        })
        .collect();
    let owned: Vec<_> = readers
        .iter()
        .map(|r| r.field_norms_by_field(&["body".into()]).unwrap())
        .collect();
    let norms: Vec<Vec<SegmentNorms<'_, '_>>> =
        owned.iter().map(|n| n.iter().map(Some).collect()).collect();
    let searchers: Vec<_> = segments
        .iter()
        .zip(&norms)
        .map(|(s, norms)| IndexSearcher::new(s, norms).unwrap())
        .collect();
    if mode.as_deref() == Some("concurrent") {
        return wire::concurrent(&root, &readers, &searchers);
    }
    if mode.as_deref() == Some("wire") {
        return wire::run(&root, &readers, &searchers);
    }
    if mode.as_deref() == Some("extended") {
        return extended::run(&root, &readers, &searchers);
    }
    let queries: Vec<_> = (0..=8)
        .map(|i| BooleanQuery {
            must: vec![TermQuery::new("bucket", i.to_string()).into()],
            ..Default::default()
        })
        .collect();
    let mut parser = request::Parser::new();
    let mut output = BufWriter::with_capacity(8192, Drain);
    let bodies = |k, from| {
        (0..=8)
            .map(|i| std::fs::read(root.join(format!("request-{k}-{i}-{from}.json"))).unwrap())
            .collect::<Vec<_>>()
    };
    let warm = bodies(10, 0);
    for i in 0..12000 {
        let n = 1 + i % 8;
        let k = if i % 2 == 0 { 10 } else { 100 };
        let (query, _, _) = parser.complete(&warm[i % 8]).unwrap();
        search_to(&readers[..n], &searchers[..n], query, 0, k, &mut output);
    }
    for n in [1, 2, 8, 32, 64] {
        for k in [10, 100] {
            for offset in [0, 7] {
                for (i, bytes) in bodies(k, offset).iter().enumerate() {
                    let (query, from, size) = parser.complete(bytes).unwrap();
                    assert_eq!((query, from, size), (&queries[i], offset, k));
                    let file =
                        std::fs::File::create(root.join(format!("rust-{n}-{k}-{i}-{from}.json")))
                            .unwrap();
                    search_to(
                        &readers[..n],
                        &searchers[..n],
                        query,
                        from,
                        size,
                        &mut BufWriter::with_capacity(8192, file),
                    );
                }
            }
            let requests = bodies(k, 0);
            for phase in ["stream", "full", "reduce", "parse", "tokenizer", "chunked"] {
                let mut sample = |i: usize| {
                    let i = i % 8;
                    match phase {
                        "stream" => {
                            let (q, from, size) = parser.complete(&requests[i]).unwrap();
                            search_to(&readers[..n], &searchers[..n], q, from, size, &mut output);
                        }
                        "full" => search_to(
                            &readers[..n],
                            &searchers[..n],
                            &queries[i],
                            0,
                            k,
                            &mut output,
                        ),
                        "reduce" => {
                            black_box(reduce(&searchers[..n], &queries[i], 0, k));
                        }
                        "parse" => {
                            black_box(parser.complete(black_box(&requests[i])).unwrap());
                        }
                        "tokenizer" => {
                            black_box(parser.parse([black_box(requests[i].as_slice())]).unwrap());
                        }
                        _ => {
                            black_box(parser.parse(requests[i].chunks(16)).unwrap());
                        }
                    }
                };
                for i in 0..256 {
                    sample(i);
                }
                let batch = if matches!(phase, "parse" | "tokenizer" | "chunked") {
                    2048
                } else {
                    32
                };
                for _ in 0..21 {
                    let start = Instant::now();
                    for i in 0..batch {
                        sample(i);
                    }
                    println!(
                        "{phase} {n} {k} {}",
                        start.elapsed().as_nanos() / batch as u128
                    );
                }
            }
        }
    }
}
