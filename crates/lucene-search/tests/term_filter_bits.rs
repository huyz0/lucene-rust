#![allow(clippy::arithmetic_side_effects)]
//! Term and term-set filters as a filter bit set (`filter_bitsets`): alone,
//! as a rewrite leaves a lone filter (boosted constant score), and several
//! ANDed, they hold exactly the documents carrying the terms, over segments
//! whose last word is full and not and with terms missing from the segment.

use lucene_index::document::{Document, Store, StringField};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::query::TermInSetQuery;
use lucene_search::vector_query::filter_bitsets;
use lucene_search::{BooleanQuery, Clause, TermQuery};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

/// Document `i`'s group (multi-valued for every fourth) and space.
fn groups(i: usize) -> Vec<String> {
    let mut g = vec![format!("g{}", i % 7)];
    if i % 4 == 0 {
        g.push(format!("g{}", 10 + i % 3));
    }
    g
}
fn space(i: usize) -> String {
    format!("s{}", (i * 31) % 50)
}

fn tis(field: &str, terms: &[&str]) -> Clause {
    Clause::TermInSet(TermInSetQuery::new(
        field,
        terms.iter().map(|t| t.as_bytes().to_vec()),
    ))
}

#[test]
fn term_filters_mark_the_documents_with_their_terms() {
    for docs in [1usize, 64, 65, 3_000] {
        let tmp = TempDir::new("term-filter-bits");
        let dir = FsDirectory::open(tmp.path());
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        for i in 0..docs {
            let mut d = Document::new();
            for g in groups(i) {
                d.add(StringField::new("acl", g, Store::No));
            }
            d.add(StringField::new("space", space(i), Store::No));
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
        w.force_merge(1).unwrap();
        w.commit().unwrap();
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let norms = vec![None; segments.len()];
        let searcher = IndexSearcher::new(&segments, &norms).unwrap();
        let marked = |clause: &Clause| {
            let bits = &filter_bitsets(&segments, clause).unwrap()[0];
            assert_eq!(bits.len(), docs);
            (0..docs).filter(|&i| bits.get(i)).collect::<Vec<_>>()
        };
        let acl = ["g1", "g3", "g11", "nosuch"];
        let spaces: Vec<String> = (0..50).step_by(3).map(|s| format!("s{s}")).collect();
        let spaces: Vec<&str> = spaces.iter().map(String::as_str).collect();
        let in_acl = |i: usize| groups(i).iter().any(|g| acl.contains(&g.as_str()));
        let in_space = |i: usize| spaces.contains(&space(i).as_str());
        let want_acl: Vec<usize> = (0..docs).filter(|&i| in_acl(i)).collect();
        let want_both: Vec<usize> = (0..docs).filter(|&i| in_acl(i) && in_space(i)).collect();

        assert_eq!(marked(&tis("acl", &acl)), want_acl, "{docs}");
        let term = Clause::Term(TermQuery::new("acl", b"g3".to_vec()));
        let want_g3: Vec<usize> = (0..docs)
            .filter(|&i| groups(i).iter().any(|g| g == "g3"))
            .collect();
        assert_eq!(marked(&term), want_g3, "{docs}");
        assert!(marked(&tis("nofield", &["x"])).is_empty());

        // a lone filter as the searcher rewrites it, and two filters ANDed
        let lone = searcher
            .rewrite(&BooleanQuery::new().with_filter([tis("acl", &acl)]))
            .unwrap();
        assert_eq!(marked(&Clause::from(lone)), want_acl, "{docs} rewritten");
        let both = BooleanQuery::new().with_filter([tis("acl", &acl), tis("space", &spaces)]);
        assert_eq!(
            marked(&Clause::from(both.clone())),
            want_both,
            "{docs} both"
        );
        let both = searcher.rewrite(&both).unwrap();
        assert_eq!(
            marked(&Clause::from(both)),
            want_both,
            "{docs} both rewritten"
        );
        // a should or must_not clause takes the ordinary path, same answer
        let not = BooleanQuery::new()
            .with_filter([tis("acl", &acl)])
            .with_must_not([tis("space", &spaces)]);
        let want_not: Vec<usize> = (0..docs).filter(|&i| in_acl(i) && !in_space(i)).collect();
        assert_eq!(marked(&Clause::from(not)), want_not, "{docs} must_not");
    }
}
