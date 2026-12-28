//! `GenSpans`' query grammar, shared by `tests/spans_fixtures.rs` and the
//! random query comparison (`tests/extended_grammar`). The Java twin is
//! `GenSpans.query`.
#![allow(dead_code, clippy::arithmetic_side_effects)]

use lucene_search::extended_query::{
    MultiTermQuery, MultiTermSource, RewriteMethod, TermRangeQuery,
};
use lucene_search::query::{PrefixQuery, RegexpQuery, WildcardQuery};
use lucene_search::spans::payloads::{
    MatchOperation, PayloadDecoder, PayloadFunction, PayloadScoreQuery, PayloadType,
    SpanPayloadCheckQuery,
};
use lucene_search::spans::SpanNode;
use lucene_search::Result;

pub fn split(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < s.len() || !out.is_empty() {
        out.push(&s[start..]);
    }
    out
}

pub fn name(spec: &str) -> &str {
    spec.split_once('(').map_or(spec, |(n, _)| n)
}

pub fn args(spec: &str) -> Vec<&str> {
    match spec.find('(') {
        None => Vec::new(),
        Some(p) => split(&spec[p + 1..spec.len() - 1]),
    }
}

pub fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn queries(a: &[&str], from: usize) -> Result<Vec<SpanNode>> {
    a[from..].iter().map(|s| query(s)).collect()
}

fn function(name: &str) -> PayloadFunction {
    match name {
        "min" => PayloadFunction::Min,
        "max" => PayloadFunction::Max,
        "avg" => PayloadFunction::Average,
        "sum" => PayloadFunction::Sum,
        _ => panic!("{name}"),
    }
}

/// A payload to match, as its type encodes it: `None` for `null`.
fn payload_arg(kind: &str, v: &str) -> Option<Vec<u8>> {
    if v == "null" {
        return None;
    }
    Some(match kind {
        "INT" => v.parse::<i32>().unwrap().to_be_bytes().to_vec(),
        "FLOAT" => v.parse::<f32>().unwrap().to_be_bytes().to_vec(),
        "BYTE" => vec![v.parse::<i8>().unwrap() as u8],
        _ => v.replace("e'", "\u{e9}").into_bytes(),
    })
}

fn multi(source: MultiTermSource, top: Option<usize>) -> SpanNode {
    let rewrite = match top {
        Some(n) => RewriteMethod::TopTermsScoringBoolean(n),
        None => RewriteMethod::default(),
    };
    SpanNode::multi_term(MultiTermQuery::new(source, rewrite))
}

/// A bare word is a term of `body`; `t(field,word)` one of another field.
pub fn query(spec: &str) -> Result<SpanNode> {
    let a = args(spec);
    Ok(match name(spec) {
        "t" => SpanNode::term(a[0], a[1]),
        "near" => SpanNode::near(queries(&a, 2)?, int(a[0]), a[1] == "true")?,
        "or" => SpanNode::or(queries(&a, 0)?)?,
        "first" => SpanNode::first(query(a[1])?, int(a[0])),
        "range" => SpanNode::position_range(query(a[2])?, int(a[0]), int(a[1])),
        "not" => SpanNode::not(query(a[0])?, query(a[1])?, int(a[2]), int(a[3]))?,
        "containing" => SpanNode::containing(query(a[0])?, query(a[1])?)?,
        "within" => SpanNode::within(query(a[0])?, query(a[1])?)?,
        "mask" => SpanNode::field_masking(query(a[1])?, a[0]),
        "prefix" => multi(MultiTermSource::Prefix(PrefixQuery::new(a[0], a[1])), None),
        "wildcard" => multi(
            MultiTermSource::Wildcard(WildcardQuery::new(a[0], a[1])),
            None,
        ),
        "regexp" => multi(MultiTermSource::Regexp(RegexpQuery::new(a[0], a[1])), None),
        "trange" => multi(
            MultiTermSource::TermRange(TermRangeQuery::new(
                a[0],
                Some(a[1].as_bytes().to_vec()),
                Some(a[2].as_bytes().to_vec()),
                a[3] == "true",
                a[4] == "true",
            )),
            None,
        ),
        "topprefix" => multi(
            MultiTermSource::Prefix(PrefixQuery::new(a[1], a[2])),
            Some(a[0].parse().unwrap()),
        ),
        "check" => {
            let pays = a[3].split('|').map(|v| payload_arg(a[0], v)).collect();
            let kind = match a[0] {
                "INT" => PayloadType::Int,
                "FLOAT" => PayloadType::Float,
                _ => PayloadType::String,
            };
            let op = match a[1] {
                "EQ" => MatchOperation::Eq,
                "GT" => MatchOperation::Gt,
                "GTE" => MatchOperation::Gte,
                "LT" => MatchOperation::Lt,
                _ => MatchOperation::Lte,
            };
            SpanNode::PayloadCheck(Box::new(SpanPayloadCheckQuery::with(
                query(a[2])?,
                pays,
                kind,
                op,
            )))
        }
        "pscore" => SpanNode::PayloadScore(Box::new(PayloadScoreQuery::new(
            query(a[2])?,
            function(a[0]),
            PayloadDecoder::Float,
            a[1] == "true",
        ))),
        _ => {
            assert!(a.is_empty(), "{spec}");
            SpanNode::term("body", spec)
        }
    })
}
