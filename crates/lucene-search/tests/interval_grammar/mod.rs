//! `GenIntervals`' source grammar, shared by `tests/intervals_fixtures.rs`
//! and the random query comparison (`tests/extended_grammar`). The Java twin
//! is `GenIntervals.source`.
#![allow(dead_code, clippy::arithmetic_side_effects)]

use std::collections::HashSet;

use lucene_search::intervals::{Intervals, IntervalsSource, PayloadFilter};
use lucene_search::Result;

fn split(s: &str) -> Vec<&str> {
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

fn name(spec: &str) -> &str {
    spec.split_once('(').map_or(spec, |(n, _)| n)
}

fn args(spec: &str) -> Vec<&str> {
    match spec.find('(') {
        None => Vec::new(),
        Some(p) => split(&spec[p + 1..spec.len() - 1]),
    }
}

fn filter(name: &str) -> PayloadFilter {
    match name {
        "even" => PayloadFilter::new(|b| b.is_some_and(|b| (b[0] as i8) % 2 == 0)),
        "null" => PayloadFilter::new(|b| b.is_none()),
        "ge1" => PayloadFilter::new(|b| b.is_some_and(|b| (b[0] as i8) >= 1)),
        "neg" => PayloadFilter::new(|b| b.is_some_and(|b| (b[0] as i8) < 0)),
        _ => panic!("{name}"),
    }
}

fn sources(a: &[&str], from: usize) -> Result<Vec<IntervalsSource>> {
    a[from..].iter().map(|s| source(s)).collect()
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn bytes(s: &str) -> Option<Vec<u8>> {
    (s != "*").then(|| s.as_bytes().to_vec())
}

/// A bare word is a term.
pub fn source(spec: &str) -> Result<IntervalsSource> {
    let a = args(spec);
    Ok(match name(spec) {
        "pt" => Intervals::term_with_payload_filter(a[0], filter(a[1])),
        "phrase" => Intervals::phrase(sources(&a, 0)?)?,
        "phraset" => Intervals::phrase_terms(&a)?,
        "or" => Intervals::or(sources(&a, 0)?)?,
        "ornr" => Intervals::or_with_rewrite(false, sources(&a, 0)?)?,
        "ordered" => Intervals::ordered(sources(&a, 0)?),
        "unordered" => Intervals::unordered(sources(&a, 0)?),
        "uno" => Intervals::unordered_no_overlaps(source(a[0])?, source(a[1])?)?,
        "maxgaps" => Intervals::maxgaps(int(a[0]), source(a[1])?)?,
        "maxwidth" => Intervals::maxwidth(int(a[0]), source(a[1])?),
        "extend" => Intervals::extend(source(a[0])?, int(a[1]), int(a[2])),
        "containing" => Intervals::containing(source(a[0])?, source(a[1])?)?,
        "notcontaining" => Intervals::not_containing(source(a[0])?, source(a[1])?)?,
        "containedby" => Intervals::contained_by(source(a[0])?, source(a[1])?)?,
        "notcontainedby" => Intervals::not_contained_by(source(a[0])?, source(a[1])?)?,
        "overlapping" => Intervals::overlapping(source(a[0])?, source(a[1])?),
        "nonoverlapping" => Intervals::non_overlapping(source(a[0])?, source(a[1])?),
        "before" => Intervals::before(source(a[0])?, source(a[1])?)?,
        "after" => Intervals::after(source(a[0])?, source(a[1])?)?,
        "within" => Intervals::within(source(a[0])?, int(a[1]), source(a[2])?)?,
        "notwithin" => Intervals::not_within(source(a[0])?, int(a[1]), source(a[2])?),
        "atleast" => Intervals::at_least(int(a[0]), sources(&a, 1)?),
        "fix" => Intervals::fix_field(a[0], source(a[1])?),
        "prefix" => {
            let max = a.get(1).map_or(128, |m| m.parse().unwrap());
            Intervals::prefix(a[0], max)?
        }
        "wildcard" => Intervals::wildcard(a[0], 128)?,
        "regexp" => Intervals::regexp(a[0], 128)?,
        "range" => Intervals::range(
            bytes(a[0]),
            bytes(a[1]),
            a[2] == "true",
            a[3] == "true",
            128,
        )?,
        "fuzzy" => {
            if a.len() == 2 {
                Intervals::fuzzy_term(a[0], int(a[1]), 0, true, 128)?
            } else {
                Intervals::fuzzy_term(
                    a[0],
                    int(a[1]),
                    int(a[2]),
                    a[3] == "true",
                    a[4].parse().unwrap(),
                )?
            }
        }
        "none" => Intervals::no_intervals(a[0]),
        "analyzed" => {
            let stop: HashSet<String> = ["the".to_string()].into_iter().collect();
            let analyzer = lucene_analysis::Analyzer::standard(Some(&stop));
            lucene_search::intervals::builder::analyzed_text(
                &a[0].replace('_', " "),
                &analyzer,
                "body",
                int(a[1]),
                a[2] == "true",
            )?
        }
        _ => {
            assert!(a.is_empty(), "{spec}");
            Intervals::term(spec)
        }
    })
}
