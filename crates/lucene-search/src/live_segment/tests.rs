//! A [`LiveSegment`] holding a subset of terms must search like the flushed
//! segment of the same documents.

use std::collections::BTreeMap;

use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
use lucene_index::concurrent_writer::LiveTerm;
use lucene_index::index_writer::{
    ExplicitDocument, ExplicitFields, IndexWriter, InvertedField, InvertedTerm,
};
use lucene_index::merge_policy::upgrade::LATEST;
use lucene_store::byte_buffers_directory::ByteBuffersDirectory;

use super::{LiveField, LiveSegment};
use crate::directory_reader::DirectoryReader;
use crate::index_searcher::{IndexSearcher, SegmentNorms};
use crate::query::{BooleanQuery, Clause, PhraseQuery, TermQuery};

/// One document: per field, its tokens in order.
type Doc = Vec<(&'static str, Vec<String>)>;

fn infos() -> Vec<FieldInfo> {
    vec![
        FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        FieldInfo::new("tag", 1).with_index_options(IndexOptions::Docs),
    ]
}

fn corpus(n: usize) -> Vec<Doc> {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    (0..n)
        .map(|_| {
            let len = 3 + (next() % 40) as usize;
            // A skewed vocabulary: low words are frequent, so some terms span
            // several 128-doc blocks.
            let body = (0..len)
                .map(|_| {
                    let r = next() % 1000;
                    format!("w{}", (r * r) / 20_000)
                })
                .collect();
            let tag = vec![format!("t{}", next() % 5)];
            vec![("body", body), ("tag", tag)]
        })
        .collect()
}

/// A field's norm: its token count, as a small positive byte.
fn norm(tokens: &[String]) -> i64 {
    tokens.len().min(127) as i64
}

fn inverted(number: i32, tokens: &[String], positions: bool) -> InvertedField {
    let mut by_term: BTreeMap<&str, Vec<i32>> = BTreeMap::new();
    for (p, t) in tokens.iter().enumerate() {
        by_term.entry(t).or_default().push(p as i32);
    }
    InvertedField {
        field_number: number,
        terms: by_term
            .into_iter()
            .map(|(t, ps)| InvertedTerm {
                term: t.as_bytes().to_vec(),
                freq: if positions { ps.len() as i32 } else { 1 },
                positions: if positions { ps } else { Vec::new() },
                offsets: Vec::new(),
                payloads: Vec::new(),
            })
            .collect(),
        norm: Some(norm(tokens)),
    }
}

fn flushed(docs: &[Doc]) -> (ByteBuffersDirectory, DirectoryReader) {
    let dir = ByteBuffersDirectory::new();
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.set_use_compound_file(false);
        w.enable_explicit_documents().unwrap();
        for info in infos() {
            w.register_field(info).unwrap();
        }
        let explicit: Vec<ExplicitDocument> = docs
            .iter()
            .map(|d| ExplicitDocument {
                stored: Vec::new(),
                fields: ExplicitFields {
                    inverted: d
                        .iter()
                        .enumerate()
                        .map(|(i, (_, toks))| inverted(i as i32, toks, i == 0))
                        .collect(),
                    ..ExplicitFields::default()
                },
            })
            .collect();
        w.add_explicit_documents(explicit).unwrap();
        w.commit().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    (dir, reader)
}

/// The live fields for `docs`, keeping only `wanted` terms (all for `None`).
fn live_fields(docs: &[Doc], wanted: Option<&[&str]>) -> Vec<LiveField> {
    infos()
        .into_iter()
        .enumerate()
        .map(|(fi, info)| {
            let positions = fi == 0;
            let mut terms: BTreeMap<String, LiveTerm> = BTreeMap::new();
            let mut norms = vec![1i64; docs.len()];
            let (mut sum_ttf, mut sum_df, mut doc_count) = (0i64, 0i64, 0i32);
            for (d, doc) in docs.iter().enumerate() {
                let toks = &doc[fi].1;
                doc_count += 1;
                norms[d] = norm(toks);
                let mut by_term: BTreeMap<&String, Vec<i32>> = BTreeMap::new();
                for (p, t) in toks.iter().enumerate() {
                    by_term.entry(t).or_default().push(p as i32);
                }
                for (t, ps) in by_term {
                    let freq = if positions { ps.len() as i32 } else { 1 };
                    sum_ttf += i64::from(freq);
                    sum_df += 1;
                    let tp = terms.entry(t.clone()).or_insert_with(|| LiveTerm {
                        term: t.as_bytes().to_vec(),
                        ..LiveTerm::default()
                    });
                    tp.docs.push((d as i32, freq));
                    if positions {
                        tp.positions.extend(ps);
                        tp.ends.push(tp.positions.len() as u32);
                    }
                }
            }
            if !positions {
                // A DOCS field's sumTotalTermFreq is its sumDocFreq.
                sum_ttf = sum_df;
            }
            let num_terms = terms.len() as i64;
            let kept = terms
                .into_iter()
                .filter(|(t, _)| wanted.is_none_or(|w| w.contains(&t.as_str())))
                .map(|(_, p)| p)
                .collect();
            LiveField {
                info,
                terms: kept,
                norms: Some(norms),
                num_terms,
                sum_total_term_freq: sum_ttf,
                sum_doc_freq: sum_df,
                doc_count,
            }
        })
        .collect()
}

fn term(f: &str, t: &str) -> Clause {
    Clause::Term(TermQuery::new(f, t.as_bytes().to_vec()))
}

fn queries() -> Vec<(BooleanQuery, Vec<&'static str>)> {
    let mut q = Vec::new();
    let mut b = BooleanQuery::new();
    b.should.push(term("body", "w0"));
    q.push((b, vec!["w0"]));
    let mut b = BooleanQuery::new();
    b.should.push(term("body", "w3"));
    b.should.push(term("body", "w20"));
    b.should.push(term("body", "w41"));
    q.push((b, vec!["w3", "w20", "w41"]));
    let mut b = BooleanQuery::new();
    b.must.push(term("body", "w1"));
    b.should.push(term("body", "w7"));
    b.filter.push(term("tag", "t2"));
    q.push((b, vec!["w1", "w7", "t2"]));
    let mut b = BooleanQuery::new();
    b.must
        .push(Clause::Phrase(PhraseQuery::new("body", ["w0", "w1"])));
    q.push((b, vec!["w0", "w1"]));
    let mut b = BooleanQuery::new();
    b.should.push(term("body", "w2"));
    b.must_not.push(term("tag", "t0"));
    q.push((b, vec!["w2", "t0"]));
    q
}

fn hits(s: &IndexSearcher<'_, '_>, q: &BooleanQuery) -> (u64, Vec<(i32, f32)>) {
    let top = s.search(q, 25).unwrap();
    (
        top.total_hits.value,
        top.score_docs.iter().map(|h| (h.doc, h.score)).collect(),
    )
}

fn live_hits(seg: &LiveSegment, q: &BooleanQuery) -> (u64, Vec<(i32, f32)>) {
    let inputs = seg.inputs().unwrap();
    let segments = [seg.segment(&inputs, 0)];
    let norms = seg.norms();
    let segment_norms: [SegmentNorms<'_, '_>; 1] = [Some(&norms)];
    let s = IndexSearcher::new(&segments, &segment_norms).unwrap();
    hits(&s, q)
}

#[test]
fn a_subset_of_terms_searches_like_the_flushed_segment() {
    let docs = corpus(700);
    let (_dir, reader) = flushed(&docs);
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader
        .field_norms_by_field(&["body".to_string(), "tag".to_string()])
        .unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    let s = IndexSearcher::new(&segments, &norms).unwrap();
    for (q, wanted) in queries() {
        let expected = hits(&s, &q);
        assert!(expected.0 > 0, "{q:?} matches nothing");
        let live =
            LiveSegment::build(&live_fields(&docs, Some(&wanted)), docs.len() as i32, &[]).unwrap();
        assert_eq!(live_hits(&live, &q), expected, "{q:?}");
    }
}

#[test]
fn deleted_documents_do_not_match() {
    let docs = corpus(300);
    let all = LiveSegment::build(&live_fields(&docs, None), 300, &[]).unwrap();
    let deleted: Vec<i32> = (0..300).step_by(3).collect();
    let some = LiveSegment::build(&live_fields(&docs, None), 300, &deleted).unwrap();
    let mut q = BooleanQuery::new();
    q.should.push(term("body", "w0"));
    let (n_all, _) = live_hits(&all, &q);
    let (n_some, top) = live_hits(&some, &q);
    assert!(n_some < n_all);
    assert!(top.iter().all(|(d, _)| d % 3 != 0));
}

#[test]
fn a_field_with_no_wanted_term_still_builds() {
    let docs = corpus(50);
    let seg = LiveSegment::build(&live_fields(&docs, Some(&["absent"])), 50, &[]).unwrap();
    let mut q = BooleanQuery::new();
    q.should.push(term("body", "w0"));
    assert_eq!(live_hits(&seg, &q).0, 0);
}

#[test]
fn malformed_input_is_refused() {
    let docs = corpus(10);
    let mut fields = live_fields(&docs, None);
    fields[0].terms.reverse();
    assert!(LiveSegment::build(&fields, 10, &[]).is_err());
    let fields = live_fields(&docs, None);
    assert!(LiveSegment::build(&fields, 9, &[]).is_err());
}

/// Build cost of a search's view (`--ignored --nocapture`, release).
#[test]
#[ignore]
fn build_cost() {
    for n in [10_000usize, 100_000] {
        let docs = corpus(n);
        for wanted in [&["w0"][..], &["w40"], &["w0", "w3", "w20", "w41"]] {
            let mut fields = live_fields(&docs, Some(wanted));
            if std::env::var("NO_NORMS").is_ok() {
                for f in &mut fields {
                    f.norms = None;
                }
            }
            if std::env::var("NO_POS").is_ok() {
                for f in &mut fields {
                    if f.info.index_options == IndexOptions::DocsAndFreqsAndPositions {
                        f.info.index_options = IndexOptions::DocsAndFreqs;
                        for t in &mut f.terms {
                            t.positions.clear();
                            t.ends.clear();
                        }
                    }
                }
            }
            if std::env::var("ONE_FIELD").is_ok() {
                fields.truncate(1);
            }
            let postings: usize = fields
                .iter()
                .flat_map(|f| &f.terms)
                .map(|t| t.docs.len())
                .sum();
            let t0 = std::time::Instant::now();
            let rounds = 20;
            for _ in 0..rounds {
                std::hint::black_box(LiveSegment::build(&fields, n as i32, &[]).unwrap());
            }
            let us = t0.elapsed().as_micros() as f64 / f64::from(rounds);
            println!("docs={n} terms={wanted:?} postings={postings} build_us={us:.0} ns_per_posting={:.1}", us * 1000.0 / postings as f64);
        }
    }
}

/// The flushed segments of `docs`, one per `split` chunk.
fn flushed_in(docs: &[Doc], split: usize) -> (ByteBuffersDirectory, DirectoryReader) {
    let dir = ByteBuffersDirectory::new();
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.set_use_compound_file(false);
        w.enable_explicit_documents().unwrap();
        for info in infos() {
            w.register_field(info).unwrap();
        }
        for chunk in docs.chunks(split) {
            let explicit: Vec<ExplicitDocument> = chunk
                .iter()
                .map(|d| ExplicitDocument {
                    stored: Vec::new(),
                    fields: ExplicitFields {
                        inverted: d
                            .iter()
                            .enumerate()
                            .map(|(i, (_, toks))| inverted(i as i32, toks, i == 0))
                            .collect(),
                        ..ExplicitFields::default()
                    },
                })
                .collect();
            w.add_explicit_documents(explicit).unwrap();
            w.commit().unwrap();
        }
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    (dir, reader)
}

#[test]
fn searched_beside_flushed_segments_it_scores_as_once_flushed() {
    let docs = corpus(700);
    // All 700 flushed, as two segments of 400 and 300.
    let (_all_dir, all) = flushed_in(&docs, 400);
    let mut all_opened = all.open_segments().unwrap();
    all_opened.open_points().unwrap();
    let all_segments = all_opened.as_open_segments();
    assert_eq!(all_segments.len(), 2);
    let all_owned = all
        .field_norms_by_field(&["body".to_string(), "tag".to_string()])
        .unwrap();
    let all_norms: Vec<SegmentNorms<'_, '_>> = all_owned.iter().map(Some).collect();
    let expected_searcher = IndexSearcher::new(&all_segments, &all_norms).unwrap();
    // The first 400 flushed, the last 300 in the buffer.
    let (_dir, flushed) = flushed_in(&docs[..400], 400);
    let mut opened = flushed.open_segments().unwrap();
    opened.open_points().unwrap();
    for (q, wanted) in queries() {
        let mut segments = opened.as_open_segments();
        let expected = hits(&expected_searcher, &q);
        let live = LiveSegment::build(&live_fields(&docs[400..], Some(&wanted)), 300, &[]).unwrap();
        let inputs = live.inputs().unwrap();
        segments.push(live.segment(&inputs, 400));
        // One average length over flushed and buffered documents, for every
        // segment.
        let average = |field: &str| {
            let flushed = segments[0].fields.field(field)?;
            let [_, ttf, _, dc] = live.field_stats(field)?;
            Some(crate::field_norms::avg_field_length(
                flushed.sum_total_term_freq + ttf,
                i64::from(flushed.doc_count) + dc,
            ))
        };
        let flushed_owned = flushed
            .field_norms_by_field(&["body".to_string(), "tag".to_string()])
            .unwrap();
        let flushed_norms: std::collections::HashMap<String, crate::field_norms::FieldNorms<'_>> =
            flushed_owned[0]
                .iter()
                .map(|(f, n)| {
                    (
                        f.clone(),
                        crate::field_norms::FieldNorms::with_avg_field_length(
                            n.data,
                            n.entry,
                            average(f).unwrap(),
                        ),
                    )
                })
                .collect();
        let live_norms = live.norms_with_average(&average);
        let norms: [SegmentNorms<'_, '_>; 2] = [Some(&flushed_norms), Some(&live_norms)];
        let s = IndexSearcher::new(&segments, &norms).unwrap();
        assert_eq!(hits(&s, &q), expected, "{q:?}");
    }
}

#[test]
fn a_field_without_positions_or_norms_searches_like_the_flushed_segment() {
    let docs = corpus(400);
    let (_dir, reader) = flushed(&docs);
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader
        .field_norms_by_field(&["body".to_string(), "tag".to_string()])
        .unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    let s = IndexSearcher::new(&segments, &norms).unwrap();
    // Scored clauses on the body without positions; the tag only filters,
    // so its norms are not read.
    let mut q = BooleanQuery::new();
    q.should.push(term("body", "w3"));
    q.should.push(term("body", "w9"));
    q.filter.push(term("tag", "t1"));
    let mut fields = live_fields(&docs, Some(&["w3", "w9", "t1"]));
    fields[0].info.index_options = IndexOptions::DocsAndFreqs;
    for t in &mut fields[0].terms {
        t.positions.clear();
        t.ends.clear();
    }
    fields[1].norms = None;
    let live = LiveSegment::build(&fields, 400, &[]).unwrap();
    assert_eq!(live_hits(&live, &q), hits(&s, &q));
}

#[test]
fn deletes_and_norms_outside_the_contract_are_refused() {
    let docs = corpus(10);
    assert!(LiveSegment::build(&live_fields(&docs, None), 10, &[10]).is_err());
    assert!(LiveSegment::build(&live_fields(&docs, None), 10, &[-1]).is_err());
    let mut fields = live_fields(&docs, None);
    fields[1].info.omit_norms = true;
    assert!(LiveSegment::build(&fields, 10, &[]).is_err());
}

/// The writer's buffer, read through a live snapshot, searches like the
/// committed segment of the same documents and deletes.
#[test]
fn the_writers_buffer_searches_like_its_committed_segment() {
    use lucene_index::buffered_updates::Term;
    use lucene_index::concurrent_writer::ConcurrentIndexWriter;

    let docs = corpus(700);
    let explicit = |d: &Doc| ExplicitDocument {
        stored: Vec::new(),
        fields: ExplicitFields {
            inverted: d
                .iter()
                .enumerate()
                .map(|(i, (_, toks))| inverted(i as i32, toks, i == 0))
                .collect(),
            ..ExplicitFields::default()
        },
    };
    let gone = Term::new("tag", b"t4".to_vec());
    fn open(dir: &ByteBuffersDirectory) -> IndexWriter<'_> {
        let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.set_use_compound_file(false);
        w.enable_explicit_documents().unwrap();
        for info in infos() {
            w.register_field(info).unwrap();
        }
        w
    }

    let committed = ByteBuffersDirectory::new();
    {
        let mut w = open(&committed);
        for d in &docs {
            w.add_explicit_documents(vec![explicit(d)]).unwrap();
        }
        w.delete_documents_by_term(std::slice::from_ref(&gone))
            .unwrap();
        w.commit().unwrap();
    }
    let reader = DirectoryReader::open(&committed).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader
        .field_norms_by_field(&["body".to_string(), "tag".to_string()])
        .unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    let s = IndexSearcher::new(&segments, &norms).unwrap();

    let buffered = ByteBuffersDirectory::new();
    let w = ConcurrentIndexWriter::new(open(&buffered), 1).unwrap();
    w.enable_live_search().unwrap();
    for d in &docs {
        w.add_explicit_documents(vec![explicit(d)]).unwrap();
    }
    w.delete_documents_by_term(&[gone]).unwrap();

    for (q, _) in queries() {
        let request = super::live_request(&Clause::Boolean(Box::new(q.clone()))).unwrap();
        let snap = w.live_snapshot(&request, None).unwrap();
        assert_eq!(snap.buffers.len(), 1);
        assert!(!snap.buffers[0].deleted.is_empty());
        let live = super::live_segments(snap).unwrap().pop().unwrap();
        let expected = hits(&s, &q);
        assert!(expected.0 > 0, "{q:?} matches nothing");
        assert_eq!(live_hits(&live, &q), expected, "{q:?}");
    }
}

/// A query's terms are read by field, with positions only for the fields a
/// phrase reads; a clause the buffers cannot answer is refused.
#[test]
fn a_query_reads_its_terms_and_refuses_what_the_buffers_cannot_answer() {
    let (q, _) = queries().swap_remove(3);
    let mut b = q.clone();
    b.should.push(term("tag", "t1"));
    b.must_not.push(term("tag", "t0"));
    let request = super::live_request(&Clause::Boolean(Box::new(b))).unwrap();
    let fields: Vec<(String, Vec<Vec<u8>>, bool)> = request
        .fields
        .into_iter()
        .map(|f| (f.field, f.terms, f.positions))
        .collect();
    assert_eq!(
        fields,
        [
            (
                "body".to_string(),
                vec![b"w0".to_vec(), b"w1".to_vec()],
                true
            ),
            (
                "tag".to_string(),
                vec![b"t0".to_vec(), b"t1".to_vec()],
                false
            ),
        ]
    );
    let mut b = BooleanQuery::new();
    b.should.push(term("body", "w0"));
    b.filter
        .push(Clause::Prefix(crate::query::PrefixQuery::new("body", "w")));
    assert!(super::live_request(&Clause::Boolean(Box::new(b))).is_none());
}

/// On segments holding points and doc values but no terms, a range or geo
/// clause reads nothing from the buffers; a clause reading terms through
/// the document package is still refused.
#[test]
fn points_and_doc_values_clauses_read_no_buffered_terms() {
    use crate::extended_query::{
        DocumentClause, ExtendedQuery, IndexOrDocValuesQuery, NumericDocValuesRangeQuery,
        PointRangeQuery,
    };
    use std::sync::Arc;
    let ext = |q: ExtendedQuery| Clause::Extended(Box::new(q));
    let range = ext(ExtendedQuery::IndexOrDocValues(IndexOrDocValuesQuery::new(
        ext(ExtendedQuery::PointRange(
            PointRangeQuery::new("num", 1, vec![0; 8], vec![1; 8]).unwrap(),
        )),
        ext(ExtendedQuery::NumericDocValuesRange(
            NumericDocValuesRangeQuery::new("num", 0, 1),
        )),
    )));
    let geo = ext(ExtendedQuery::Document(DocumentClause::new(
        "geo",
        Arc::new(
            crate::document::geo::LatLonPointDistanceQuery::new("loc", 10.0, 20.0, 5e5).unwrap(),
        ),
    )));
    let mut b = BooleanQuery::new();
    b.must.push(term("body", "w0"));
    b.filter.push(range);
    b.filter.push(geo);
    let request = super::whole_request(&[&Clause::Boolean(Box::new(b.clone()))]).unwrap();
    let fields: Vec<&str> = request.fields.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(fields, ["body"]);
    let terms = ext(ExtendedQuery::Document(DocumentClause::new(
        "term",
        Arc::new(
            crate::document::doc_values_queries::TermConstantScoreQuery {
                field: "tag".into(),
                term: b"t0".to_vec(),
            },
        ),
    )));
    b.filter.push(terms);
    assert!(super::whole_request(&[&Clause::Boolean(Box::new(b))]).is_none());
}

/// A k-NN query rewritten to its hits (`DocAndScoreQuery`) reads no terms
/// and no points: a search of it, filtered by a term, asks the buffers only
/// for that term.
#[test]
fn knn_hits_read_no_terms_or_points() {
    use crate::extended_query::{DocAndScoreQuery, ExtendedQuery};
    let hits = Clause::Extended(Box::new(ExtendedQuery::DocAndScore(DocAndScoreQuery::new(
        vec![(3, 0.5), (40, 0.25)],
        &[0, 32],
    ))));
    let mut b = BooleanQuery::new();
    b.must.push(hits.clone());
    b.filter.push(term("tag", "even"));
    let b = Clause::Boolean(Box::new(b));
    let request = super::whole_request(&[&b]).unwrap();
    let fields: Vec<&str> = request.fields.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(fields, ["tag"]);
    assert!(!super::reads_points(&[&hits]));
    assert!(super::whole_request(&[&hits]).unwrap().fields.is_empty());
}

#[test]
fn live_deletions_mask_docs_without_removing_their_terms() {
    let mut fields = live_fields(&corpus(10), None);
    let all = LiveSegment::build(&fields, 10, &[]).unwrap();
    assert!(all.live_docs().is_none());
    let masked = LiveSegment::build(&fields, 10, &[0, 9]).unwrap();
    assert!(masked.fields().field("body").is_some());
    let live = masked.live_docs().unwrap();
    assert!(!live.get(0));
    assert!(live.get(1));
    assert!(!live.get(9));
    for bad in [-1, 10] {
        fields[0].terms[0].docs[0].0 = bad;
        let Err(err) = LiveSegment::build(&fields, 10, &[]) else {
            panic!("accepted doc id {bad}")
        };
        assert!(err
            .to_string()
            .contains(&format!("document {bad} outside 0..10")));
    }
}

fn tagged_doc(body: &str) -> Doc {
    vec![
        ("body", body.split_whitespace().map(String::from).collect()),
        ("tag", vec!["green".into()]),
    ]
}

#[test]
fn span_near_stops_at_a_missing_term_but_span_or_checks_every_branch() {
    use crate::query::SpanQuery;
    use crate::span_search::require_span_positions;

    let (_dir, reader) = flushed(&[tagged_doc("alpha beta")]);
    let opened = reader.open_segments().unwrap();
    let fields = opened.as_open_segments()[0].fields;
    let tag = SpanQuery::span_term("tag", "green");
    for missing in [
        SpanQuery::span_term("tag", "absent"),
        SpanQuery::span_term("unknown", "green"),
    ] {
        let near = SpanQuery::span_near([missing, tag.clone()], 0, true);
        require_span_positions(fields, &near).unwrap();
    }
    let positioned = SpanQuery::span_near(
        [
            SpanQuery::span_term("body", "alpha"),
            SpanQuery::span_term("body", "beta"),
        ],
        0,
        true,
    );
    let or = SpanQuery::span_or([positioned, tag]);
    let error = require_span_positions(fields, &or).unwrap_err();
    assert!(matches!(error, crate::Error::IllegalState(message)
        if message.contains("tag") && message.contains("term=green")));
}

#[test]
fn phrase_prefix_expands_in_leaf_order_and_matches_all_three_positions() {
    use crate::extended_query::MultiPhrasePrefixQuery;
    let docs = [
        tagged_doc("the red z2 z3 z4 z5"),
        tagged_doc("red the z2"),
        tagged_doc("the red z1 z2 z6 z7"),
        tagged_doc("the red z8 z9"),
    ];
    let (_dir, reader) = flushed_in(&docs, 2);
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 2);
    let prefix = |field| {
        MultiPhrasePrefixQuery::new(
            field,
            vec![
                vec![b"the".to_vec()],
                vec![b"red".to_vec()],
                vec![b"z".to_vec()],
            ],
            vec![0, 1, 2],
            0,
        )
        .unwrap()
        .with_max_expansions(8)
    };
    let resolved = prefix("body").resolve(&segments).unwrap();
    let Clause::MultiPhrase(phrase) = &resolved else {
        panic!("expected a phrase")
    };
    assert_eq!(
        phrase.term_arrays[2],
        ["z2", "z3", "z4", "z5", "z1", "z6", "z7", "z8"].map(|term| term.as_bytes().to_vec())
    );
    let query = BooleanQuery::new().with_must([resolved]);
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut docs: Vec<_> = hits(&searcher, &query)
        .1
        .into_iter()
        .map(|(doc, _)| doc)
        .collect();
    docs.sort_unstable();
    assert_eq!(docs, [0, 2, 3]);
    let missing = prefix("absent").resolve(&segments).unwrap();
    assert_eq!(
        searcher
            .count(&BooleanQuery::new().with_must([missing]))
            .unwrap(),
        0
    );
}

/// Queries of every kind of scored clause around a term that brings its own
/// document frequency, some using that term again without one, which counts
/// when it comes last.
fn own_frequencies() -> Vec<BooleanQuery> {
    use crate::extended_query::{ExtendedQuery, IndriAndQuery, SynonymQuery};
    use crate::query::{DisjunctionMaxQuery, MultiPhraseQuery, SpanQuery};
    let own = || Clause::Term(TermQuery::new("body", "w1").with_doc_freq(2));
    let mut nested = BooleanQuery::new();
    nested.should.push(own());
    nested.should.push(term("body", "w7"));
    let either = DisjunctionMaxQuery::new([own(), term("body", "w3")], 0.5);
    let phrase = MultiPhraseQuery::new("body", [vec!["w0", "w1"], vec!["w2"]]);
    let span = SpanQuery::SpanNear {
        clauses: vec![
            SpanQuery::span_term("body", "w1"),
            SpanQuery::span_term("body", "w0"),
        ],
        slop: 3,
        in_order: false,
    };
    let synonyms = SynonymQuery::new("body", [("w1", 1.0), ("w4", 0.5)]).unwrap();
    let indri = IndriAndQuery::new([own(), term("body", "w5")]);
    [
        Clause::Boolean(Box::new(nested)),
        Clause::DisjunctionMax(Box::new(either)),
        Clause::MultiPhrase(phrase),
        Clause::Span(span),
        Clause::Extended(Box::new(ExtendedQuery::Synonym(synonyms))),
        Clause::Extended(Box::new(ExtendedQuery::IndriAnd(indri))),
    ]
    .into_iter()
    .flat_map(|clause| {
        [[own(), clause.clone()], [clause, own()]].map(|clauses| {
            let mut q = BooleanQuery::new();
            q.should.extend(clauses);
            q
        })
    })
    .collect()
}

/// Segments whose dictionaries count deleted documents, searched with the
/// statistics of the live ones, score as a segment of those alone, and the
/// pruned best are the head of the whole ranking.
#[test]
fn given_statistics_replace_those_of_the_dictionaries() {
    use crate::index_searcher::StatisticsSource;
    use crate::similarities::{CollectionStatistics, TermStatistics};

    /// `(docCount, sumTotalTermFreq, sumDocFreq)` by field, `docFreq` by term.
    struct Live(
        BTreeMap<String, (i64, i64, i64)>,
        BTreeMap<(String, Vec<u8>), i64>,
    );
    impl StatisticsSource for Live {
        fn term_statistics(
            &self,
            field: &str,
            term: &[u8],
            local: TermStatistics,
        ) -> crate::Result<TermStatistics> {
            let n = self.1.get(&(field.to_string(), term.to_vec()));
            Ok(TermStatistics {
                doc_freq: n.copied().unwrap_or(0),
                ..local
            })
        }
        fn collection_statistics(
            &self,
            field: &str,
            local: Option<CollectionStatistics>,
        ) -> crate::Result<Option<CollectionStatistics>> {
            let (doc_count, sum_total_term_freq, sum_doc_freq) = self.0[field];
            Ok(local.map(|l| CollectionStatistics {
                doc_count,
                sum_total_term_freq,
                sum_doc_freq,
                ..l
            }))
        }
    }

    let docs = corpus(3_000);
    let deleted = |d: usize| d % 3 == 1;
    let kept: Vec<Doc> = (0..docs.len())
        .filter(|&d| !deleted(d))
        .map(|d| docs[d].clone())
        .collect();
    let whole = live_fields(&kept, None);
    let mut live = Live(BTreeMap::new(), BTreeMap::new());
    for f in &whole {
        let sums = (
            i64::from(f.doc_count),
            f.sum_total_term_freq,
            f.sum_doc_freq,
        );
        live.0.insert(f.info.name.clone(), sums);
        for t in &f.terms {
            let key = (f.info.name.clone(), t.term.clone());
            live.1.insert(key, t.docs.len() as i64);
        }
    }
    let alone = LiveSegment::build(&whole, kept.len() as i32, &[]).unwrap();
    // The same documents and the deleted ones, in two segments.
    let split = 1_800;
    let parts: Vec<LiveSegment> = [&docs[..split], &docs[split..]]
        .iter()
        .zip([0, split])
        .map(|(part, from)| {
            let gone: Vec<i32> = (0..part.len())
                .filter(|&d| deleted(d + from))
                .map(|d| d as i32)
                .collect();
            LiveSegment::build(&live_fields(part, None), part.len() as i32, &gone).unwrap()
        })
        .collect();
    assert!(parts.iter().all(|p| p.encoded_bytes() > 0));
    let inputs: Vec<_> = parts.iter().map(|p| p.inputs().unwrap()).collect();
    let segments: Vec<_> = parts
        .iter()
        .zip(&inputs)
        .zip([0, split as i32])
        .map(|((p, i), base)| p.segment(i, base))
        .collect();
    let average = |f: &str| {
        let (count, total, _) = live.0[f];
        Some(crate::field_norms::avg_field_length(total, count))
    };
    let norms: Vec<_> = parts
        .iter()
        .map(|p| p.norms_with_average(&average))
        .collect();
    let norms: Vec<SegmentNorms<'_, '_>> = norms.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    for q in queries()
        .into_iter()
        .map(|(q, _)| q)
        .chain(own_frequencies())
    {
        let want = live_hits(&alone, &q);
        let found = |n: usize| {
            let top = searcher.search_with_statistics(&q, n, &live).unwrap();
            let hits: Vec<(i32, f32)> = top
                .score_docs
                .iter()
                .map(|h| {
                    let before = (0..h.doc as usize).filter(|&d| deleted(d)).count();
                    (h.doc - before as i32, h.score)
                })
                .collect();
            hits
        };
        assert_eq!(found(want.1.len().max(1)), want.1, "{q:?}");
        assert_eq!(found(5), want.1[..want.1.len().min(5)], "{q:?}");
    }
}

/// Counts and sorts read a field's skip index: a buffer's run, whose fields
/// are encoded when first read, has it as a written segment does.
#[test]
fn a_run_with_skip_indexes_counts_and_sorts_like_a_segment() {
    use crate::extended_query::{ExtendedQuery, NumericDocValuesRangeQuery};
    use crate::query::{FieldExistsQuery, MatchAllDocsQuery};
    use crate::top_field::{search_sorted, SortField, SortType};
    use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType};
    use lucene_codecs::stored_fields::{FieldValue, StoredField};
    use lucene_index::concurrent_writer::{ConcurrentIndexWriter, LeanSegment};

    const N: i32 = 5000;
    let open = |dir| -> IndexWriter<'_> {
        let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.enable_explicit_documents().unwrap();
        let skipped = DocValuesSkipIndexType::Range;
        let city = FieldInfo::new("city", 0);
        w.register_field(city.with_doc_values(DocValuesType::Sorted, skipped, -1))
            .unwrap();
        let num = FieldInfo::new("num", 1);
        w.register_field(num.with_doc_values(DocValuesType::Numeric, skipped, -1))
            .unwrap();
        w
    };
    // The least of both come last.
    let document = |i: i32| ExplicitDocument {
        stored: Vec::new(),
        fields: ExplicitFields {
            doc_values: [
                (0, FieldValue::Binary(format!("c{:05}", N - i).into_bytes())),
                (1, FieldValue::Long(i64::from(N - i))),
            ]
            .into_iter()
            .filter(|_| i % 5 > 0)
            .map(|(field_number, value)| StoredField {
                field_number,
                value,
            })
            .collect(),
            ..ExplicitFields::default()
        },
    };
    let empty = ByteBuffersDirectory::new();
    open(&empty).commit().unwrap();
    let written = ByteBuffersDirectory::new();
    let mut w = open(&written);
    w.add_explicit_documents((0..N).map(document).collect())
        .unwrap();
    w.commit().unwrap();
    let unused = ByteBuffersDirectory::new();
    let w = ConcurrentIndexWriter::new(open(&unused), 1).unwrap();
    w.enable_live_search().unwrap();
    for i in 0..N {
        // One at a time: together they would be a block.
        w.add_explicit_documents(vec![document(i)]).unwrap();
    }
    let id = w.open_live_view(None).unwrap().buffers[0].id;
    let none = std::collections::HashMap::new();
    let lean = w.live_lean_segment(id, 0..N, none, &[], true, &unused, "_b");
    let LeanSegment::Parts(parts, lazy) = lean.unwrap() else {
        panic!("a run kept as columns is built in memory");
    };
    let run =
        crate::directory_reader::SegmentReader::from_lean_parts("_b".into(), *parts, lazy).unwrap();
    let run = DirectoryReader::open(&empty)
        .unwrap()
        .with_readers_appended(vec![run])
        .unwrap();
    let answers = |reader: &DirectoryReader| {
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let norms = vec![None; segments.len()];
        let searcher = IndexSearcher::new(&segments, &norms).unwrap();
        let count = |clause: Clause| {
            let mut q = BooleanQuery::new();
            q.filter.push(clause);
            searcher.count(&q).unwrap()
        };
        let exists = |field| count(Clause::Exists(FieldExistsQuery::new(field)));
        let range = NumericDocValuesRangeQuery::new("num", 1, 1000);
        let range = ExtendedQuery::NumericDocValuesRange(range);
        let counts = [
            exists("city"),
            exists("num"),
            count(Clause::Extended(Box::new(range))),
        ];
        let mut all = BooleanQuery::new();
        all.must.push(MatchAllDocsQuery::new(N).into());
        let readers = reader.segment_readers();
        let first = |mut by: SortField| {
            by.missing = i64::MAX;
            let top = search_sorted(&segments, readers, &all, &norms, &[by], 5, 10, None).unwrap();
            top.hits.iter().map(|d| d.doc).collect::<Vec<i32>>()
        };
        let city = first(SortField::string("city", false));
        (
            counts,
            city,
            first(SortField::numeric("num", SortType::Long, false)),
        )
    };
    let want = answers(&DirectoryReader::open(&written).unwrap());
    let last = vec![4999, 4998, 4997, 4996, 4994];
    assert_eq!(want, ([4000, 4000, 800], last.clone(), last));
    assert_eq!(answers(&run), want);
}
