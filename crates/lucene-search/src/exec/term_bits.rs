//! A filter of term and term-set clauses turned into a bit set a posting list
//! at a time: each term's documents are ORed into the clause's words
//! (Lucene's `DocIdSetIterator.intoBitSet`, which `BitSet.of` reaches for a
//! disjunction's iterator), and the clauses of a conjunction are ANDed word by
//! word. The documents are exactly the ones the clause's scorer would mark;
//! only the cost differs.
//!
//! This is the shape of a permission filter (`terms` on groups, `terms` on
//! spaces) handed to a k-NN search: on 90k documents, two term sets of 6 and
//! 90 terms matching 86% of them took 4.7 ms through the scorer one document
//! at a time and 0.3 ms this way; Java's filtered k-NN builds the same set in
//! about 1.5 ms.

use crate::query::Clause;
use crate::Result;

/// The live-agnostic match words of `clause` over `seg` when it is a term, a
/// term set, or a boolean of only required ones (`must`, `filter`, no
/// `should` or `must_not`); `None` for any other clause or a segment without
/// postings, which the caller matches the ordinary way.
pub(crate) fn term_filter_words(
    seg: &crate::multi_segment::OpenSegment<'_>,
    clause: &Clause,
    len: usize,
) -> Result<Option<Vec<u64>>> {
    let Some(parts) = required_terms(clause) else {
        return Ok(None);
    };
    let (Some(doc_in), Some(max_doc)) = (seg.doc_in, seg.max_doc) else {
        return Ok(None);
    };
    let n = len.div_ceil(64);
    let mut acc: Option<Vec<u64>> = None;
    let mut reuse = None;
    for part in parts {
        let mut words = vec![0u64; n];
        let (field, terms): (&str, Vec<&[u8]>) = match part {
            Clause::Term(t) => (&t.field, vec![&t.term[..]]),
            Clause::TermInSet(q) => (&q.field, q.terms.iter().map(|t| &t[..]).collect()),
            _ => unreachable!("checked above"),
        };
        if let Some(ft) = seg.fields.field(field) {
            for t in terms {
                if let Some(seeked) = ft.seek_term_state(t)? {
                    ft.or_docs_into(&seeked, doc_in, max_doc, &mut words, &mut reuse)?;
                }
            }
        }
        match acc.as_mut() {
            None => acc = Some(words),
            Some(a) => a.iter_mut().zip(&words).for_each(|(x, y)| *x &= *y),
        }
    }
    Ok(acc)
}

/// The term and term-set clauses `clause` requires, when that is all it is.
fn required_terms(clause: &Clause) -> Option<Vec<&Clause>> {
    let parts: Vec<&Clause> = match unscored(clause) {
        Clause::Boolean(b)
            if b.should.is_empty()
                && b.must_not.is_empty()
                && b.minimum_should_match == 0
                && !(b.must.is_empty() && b.filter.is_empty()) =>
        {
            b.must.iter().chain(&b.filter).map(unscored).collect()
        }
        c => vec![c],
    };
    parts
        .iter()
        .all(|c| matches!(c, Clause::Term(_) | Clause::TermInSet(_)))
        .then_some(parts)
}

/// `clause` without the boost and constant-score wrappers a rewrite puts
/// around a lone filter (`BoostQuery(ConstantScoreQuery(q), 0)`): they change
/// scores, not matches.
fn unscored(mut clause: &Clause) -> &Clause {
    loop {
        clause = match clause {
            Clause::Boost(b) => &b.inner,
            Clause::ConstantScore(c) => &c.inner,
            _ => return clause,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::{BooleanQuery, TermInSetQuery, TermQuery};

    #[test]
    fn other_clauses_take_the_ordinary_path() {
        let should = BooleanQuery {
            should: vec![Clause::Term(TermQuery::new("f", b"a".to_vec()))],
            ..BooleanQuery::default()
        };
        let empty = BooleanQuery::default();
        for c in [
            Clause::Boolean(Box::new(should)),
            Clause::Boolean(Box::new(empty)),
            Clause::Prefix(crate::query::PrefixQuery::new("f", b"a".to_vec())),
        ] {
            assert!(required_terms(&c).is_none(), "{c:?}");
        }
        let both = BooleanQuery {
            filter: vec![
                Clause::Term(TermQuery::new("f", b"a".to_vec())),
                Clause::TermInSet(TermInSetQuery::new("g", [b"x".to_vec(), b"y".to_vec()])),
            ],
            ..BooleanQuery::default()
        };
        assert_eq!(
            required_terms(&Clause::Boolean(Box::new(both))).map(|p| p.len()),
            Some(2)
        );
    }
}
