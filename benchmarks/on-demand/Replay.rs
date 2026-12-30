//! Line protocol shared with Replay.java. One index stays open across all rounds.
use lucene_search::{
    collector::TotalHitsRelation,
    directory_reader::DirectoryReader,
    index_searcher::IndexSearcher,
    multi_segment::search_boolean_query_multi_segment_maxscore_counting_split as search,
    query::{
        Clause, FuzzyQuery, PhraseQuery, PointsRangeQuery, PrefixQuery, SpanQuery, WildcardQuery,
    },
    BooleanQuery, TermQuery,
};
use lucene_store::FsDirectory;
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};

pub fn run<T>(before: impl Fn() -> T, after: impl Fn(T, usize)) {
    let index = std::env::args().nth(1).expect("index");
    let reader = DirectoryReader::open(&FsDirectory::open(index)).unwrap();
    // The Java driver searches with `setQueryCache(null)`; without the same
    // here, a repeated count is answered from our segment query cache.
    reader.disable_query_caching();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let fields = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<_> = fields.iter().map(Some).collect();
    // `IndexSearcher.search` rewrites before it builds scorers, and so does
    // OpenSearch's JVM before it hands the plugin a query: time the same.
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut parts = line.split_whitespace();
        let count: usize = parts.next().unwrap().parse().unwrap();
        let top: usize = parts.next().unwrap().parse().unwrap();
        let limit: u64 = parts.next().unwrap().parse().unwrap();
        let kind = parts.clone().next().unwrap();
        let query = if kind == "@and" {
            BooleanQuery {
                must: parts
                    .skip(1)
                    .map(|t| Clause::Term(TermQuery::new("body", t.as_bytes().to_vec())))
                    .collect(),
                ..Default::default()
            }
        } else if kind.starts_with('@') {
            parts.next();
            let mut q = BooleanQuery::new();
            let term = parts.clone().next().unwrap().as_bytes().to_vec();
            let mut return_query = false;
            let clause = match kind {
                "@phrase" => Clause::Phrase(PhraseQuery {
                    field: "body".into(),
                    terms: parts.map(|t| t.as_bytes().to_vec()).collect(),
                    ..Default::default()
                }),
                "@permit" => {
                    let filter = parts.next().unwrap();
                    q.filter.push(Clause::Term(TermQuery::new(
                        "body",
                        filter.as_bytes().to_vec(),
                    )));
                    Clause::Boolean(Box::new(BooleanQuery::new().with_should(
                        parts.map(|t| TermQuery::new("body", t.as_bytes().to_vec())),
                    )))
                }
                "@range" => {
                    q.filter
                        .push(Clause::PointsRange(PointsRangeQuery::new("day", 90, 119)));
                    Clause::Boolean(Box::new(BooleanQuery::new().with_should(
                        parts.map(|t| TermQuery::new("body", t.as_bytes().to_vec())),
                    )))
                }
                "@orrange" => {
                    // Terms beside a range, all optional: a union of a
                    // leg and a non-term clause.
                    q.should.extend(
                        parts.map(|t| Clause::Term(TermQuery::new("body", t.as_bytes().to_vec()))),
                    );
                    q.should
                        .push(Clause::PointsRange(PointsRangeQuery::new("day", 90, 119)));
                    return_query = true;
                    Clause::Term(TermQuery::new("body", Vec::new()))
                }
                "@andphrase" | "@orphrase" => {
                    let head = Clause::Term(TermQuery::new("body", term));
                    parts.next();
                    let phrase = Clause::Phrase(PhraseQuery {
                        field: "body".into(),
                        terms: parts.map(|t| t.as_bytes().to_vec()).collect(),
                        ..Default::default()
                    });
                    if kind == "@andphrase" {
                        q.must.push(head);
                        q.must.push(phrase);
                    } else {
                        q.should.push(head);
                        q.should.push(phrase);
                    }
                    return_query = true;
                    Clause::Term(TermQuery::new("body", Vec::new()))
                }
                "@andspan" | "@orspan" => {
                    // `head` beside `spanOr(near(a, b), near(a, c))`, slop 2, in order.
                    let head = Clause::Term(TermQuery::new("body", term));
                    parts.next();
                    let w: Vec<&str> = parts.collect();
                    let near = |x: &str, y: &str| {
                        SpanQuery::span_near(
                            [x, y].map(|t| SpanQuery::span_term("body", t.as_bytes().to_vec())),
                            2,
                            true,
                        )
                    };
                    let span =
                        Clause::Span(SpanQuery::span_or([near(w[0], w[1]), near(w[0], w[2])]));
                    if kind == "@andspan" {
                        q.must.push(head);
                        q.must.push(span);
                    } else {
                        q.should.push(head);
                        q.should.push(span);
                    }
                    return_query = true;
                    Clause::Term(TermQuery::new("body", Vec::new()))
                }
                "@prefix" => Clause::Prefix(PrefixQuery::new("body", term)),
                "@wildcard" => Clause::Wildcard(WildcardQuery::new("body", term)),
                "@fuzzy" => Clause::Fuzzy(FuzzyQuery {
                    field: "body".into(),
                    term,
                    max_edits: 1,
                    prefix_length: 0,
                    transpositions: true,
                    max_expansions: 50,
                }),
                _ => panic!("unknown query kind"),
            };
            if !return_query {
                q.must.push(clause);
            }
            q
        } else {
            BooleanQuery::new()
                .with_should(parts.map(|t| TermQuery::new("body", t.as_bytes().to_vec())))
        };
        let mut times = Vec::with_capacity(count);
        let mut result = None;
        let mark = before();
        for _ in 0..count {
            let start = Instant::now();
            let rewritten = searcher.rewrite(&query).unwrap();
            let answer = search(&segments, &rewritten, &norms, top, limit).unwrap();
            times.push(start.elapsed().as_nanos());
            result = Some(std::hint::black_box(answer));
        }
        after(mark, count);
        let (hits, total) = result.unwrap();
        print!(
            "{} {}",
            total.value,
            if total.relation == TotalHitsRelation::EqualTo {
                "eq"
            } else {
                "gte"
            }
        );
        for h in hits {
            print!(" {}:{}", h.doc_id, h.score);
        }
        print!("\t");
        for t in times {
            print!(" {t}");
        }
        println!();
        io::stdout().flush().unwrap();
    }
}
