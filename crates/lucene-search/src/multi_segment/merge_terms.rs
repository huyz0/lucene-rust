//! `BooleanQuery.rewrite`'s "Deduplicate SHOULD clauses by summing up their
//! boosts" (and its `MUST` twin) for terms a clause only names once it is
//! rewritten over the reader: `a~ OR a` is, to Lucene, a boolean over `a~`'s
//! terms with `a` counted twice, not two clauses that both score `a`.
//!
//! A fuzzy, blended or scoring multi-term clause is expanded where it is
//! scored, after the query's own rewrite. So once the statistics pass has the
//! reader-wide expansions, a boolean whose clauses share a term is spelled out
//! and rewritten again. Every other query is left as it is.
//!
//! The merged clause scores with the statistics of the first one that names
//! the term. Lucene does the same for clauses of equal boost; for others its
//! choice follows a hash seeded in each JVM, so either answer is Lucene's.

use std::borrow::Cow;
use std::collections::HashSet;

use crate::exec::extended::blended_expansion;
use crate::extended_query::{BlendedRewrite, BlendedTermQuery, ExtendedQuery};
use crate::query::{BooleanQuery, BoostQuery, Clause, ConstantScoreQuery, TermQuery};
use crate::{GlobalStats, Result};

/// `query` as a scored search runs it: with the clauses that share a term
/// merged, given the expansions and statistics in `global`.
///
/// # Errors
/// What building an expansion's clauses reports.
pub fn merge_terms<'q>(
    global: Option<&GlobalStats>,
    query: &'q BooleanQuery,
) -> Result<Cow<'q, BooleanQuery>> {
    let merged = match global {
        Some(g) => boolean(query, g)?,
        None => None,
    };
    Ok(match merged {
        None => Cow::Borrowed(query),
        Some(Clause::Boolean(q)) => Cow::Owned(*q),
        Some(other) => Cow::Owned(BooleanQuery::new().with_must([other])),
    })
}

/// [`merge_terms`] for a clause that scores.
pub(crate) fn merge_in<'q>(global: Option<&GlobalStats>, c: &'q Clause) -> Result<Cow<'q, Clause>> {
    let merged = match global {
        Some(g) => merge_clause(c, g)?,
        None => None,
    };
    Ok(merged.map_or(Cow::Borrowed(c), Cow::Owned))
}

/// `None` when nothing changes.
fn merge_clause(c: &Clause, global: &GlobalStats) -> Result<Option<Clause>> {
    Ok(match c {
        Clause::Boolean(q) => boolean(q, global)?,
        Clause::Boost(b) => merge_clause(&b.inner, global)?
            .map(|inner| Clause::Boost(Box::new(BoostQuery::new(inner, b.boost)))),
        // With a tie breaker of 1 it is the sum of its clauses.
        Clause::DisjunctionMax(_) if summed(c).is_some() && expands(c) => {
            let sum = BooleanQuery::new().with_should(summed(c).unwrap_or_default().to_vec());
            boolean(&sum, global)?
        }
        Clause::DisjunctionMax(d) => replaced(&d.disjuncts, global)?.map(|disjuncts| {
            let mut d = d.clone();
            d.disjuncts = disjuncts;
            Clause::DisjunctionMax(d)
        }),
        Clause::Extended(e) => e
            .rewrite_children(&mut |c| merge_clause(c, global))?
            .map(|e| Clause::Extended(Box::new(e))),
        _ => None,
    })
}

/// `clauses` with each one [`merge_clause`] changes replaced.
fn replaced(clauses: &[Clause], global: &GlobalStats) -> Result<Option<Vec<Clause>>> {
    let mut out: Option<Vec<Clause>> = None;
    for (i, c) in clauses.iter().enumerate() {
        if let Some(new) = merge_clause(c, global)? {
            out.get_or_insert_with(|| clauses.to_vec())[i] = new;
        }
    }
    Ok(out)
}

fn boolean(q: &BooleanQuery, global: &GlobalStats) -> Result<Option<Clause>> {
    let (must, should) = (replaced(&q.must, global)?, replaced(&q.should, global)?);
    let inner = (must.is_some() || should.is_some()).then(|| {
        let mut inner = q.clone();
        inner.must = must.unwrap_or(inner.must);
        inner.should = should.unwrap_or(inner.should);
        inner
    });
    let q = inner.as_ref().unwrap_or(q);
    // Only a query that asks for at most one of its `SHOULD` clauses has them
    // flattened and merged. A `MUST` clause merges when it is one term.
    let merges = (q.minimum_should_match <= 1 && share_a_term(&q.should, usize::MAX, global))
        || share_a_term(&q.must, 1, global);
    if !merges {
        return Ok(inner.map(|q| Clause::Boolean(Box::new(q))));
    }
    let mut spelled = q.clone();
    for c in spelled.must.iter_mut().chain(&mut spelled.should) {
        spell_out(c, global)?;
    }
    Ok(Some(spelled.rewrite()))
}

/// The field and bytes of a scored term.
type Key<'q> = (&'q str, &'q [u8]);

/// Whether two of `clauses` score the same term, one of them through its
/// rewrite. A rewrite to more than `limit` terms stays a clause of its own.
fn share_a_term(clauses: &[Clause], limit: usize, global: &GlobalStats) -> bool {
    if clauses.len() < 2 || !clauses.iter().any(expands) {
        return false;
    }
    let mut seen = HashSet::new();
    let mut keys = Vec::new();
    for c in clauses {
        keys.clear();
        push_keys(c, global, &mut keys);
        if keys.len() <= limit && keys.iter().any(|&k| !seen.insert(k)) {
            return true;
        }
    }
    false
}

/// Whether `DisjunctionMaxQuery.rewrite` gives a plain disjunction, or the one
/// clause there is.
fn adds_up(clauses: usize, tie_breaker: f32) -> bool {
    clauses == 1 || tie_breaker == 1.0
}

/// Whether a blended query scores as a boolean over its terms.
fn blends_to_boolean(b: &BlendedTermQuery) -> bool {
    match b.rewrite {
        BlendedRewrite::Boolean => true,
        BlendedRewrite::DisjunctionMax(tie_breaker) => adds_up(b.terms.len(), tie_breaker),
    }
}

/// The clauses of a query that is their plain disjunction, which a boolean it
/// is a `SHOULD` clause of takes in as its own.
fn summed(c: &Clause) -> Option<&[Clause]> {
    match c {
        Clause::Boolean(q) if q.is_pure_disjunction() => Some(&q.should),
        Clause::DisjunctionMax(d) if adds_up(d.disjuncts.len(), d.tie_breaker) => {
            Some(&d.disjuncts)
        }
        _ => None,
    }
}

/// Whether `c` is scored through a rewrite to a boolean over terms, or sums
/// up a clause that is.
fn expands(c: &Clause) -> bool {
    if let Some(clauses) = summed(c) {
        return clauses.iter().any(expands);
    }
    match c {
        Clause::Fuzzy(_) => true,
        Clause::Boost(b) => b.boost != 0.0 && expands(&b.inner),
        Clause::Extended(e) => match &**e {
            ExtendedQuery::MultiTerm(_) => true,
            ExtendedQuery::Blended(b) => blends_to_boolean(b),
            _ => false,
        },
        _ => false,
    }
}

/// The terms `c` is, or is rewritten to. One with a boost of 0 is a constant
/// ([`boosted_term`]) and not among them.
fn push_keys<'q>(c: &'q Clause, global: &'q GlobalStats, out: &mut Vec<Key<'q>>) {
    if let Some(clauses) = summed(c) {
        clauses.iter().for_each(|c| push_keys(c, global, out));
        return;
    }
    match c {
        Clause::Term(t) => out.push((&t.field, &t.term)),
        Clause::Boost(b) if b.boost == 0.0 => {}
        // A boosted boolean is not flattened, unless it is one term.
        Clause::Boost(b) => {
            let start = out.len();
            push_keys(&b.inner, global, out);
            if out.len().saturating_sub(start) > 1 {
                out.truncate(start);
            }
        }
        Clause::Phrase(p) if p.terms.len() == 1 => {
            out.extend(p.terms.iter().map(|t| (&*p.field, &**t)));
        }
        Clause::MultiPhrase(m) if m.term_arrays.len() == 1 => {
            out.extend(m.term_arrays.iter().flatten().map(|t| (&*m.field, &**t)));
        }
        Clause::Fuzzy(q) => {
            if let Some(e) = global.fuzzy(q) {
                let scored = e.terms.iter().filter(|(_, boost)| *boost != 0.0);
                out.extend(scored.map(|(t, _)| (&*q.field, &**t)));
            }
        }
        Clause::Extended(e) => match &**e {
            ExtendedQuery::Blended(b) if blends_to_boolean(b) => {
                let scored = b.terms.iter().filter(|(_, _, boost)| *boost != 0.0);
                out.extend(scored.map(|(f, t, _)| (&**f, &**t)));
            }
            ExtendedQuery::Synonym(s) => {
                if let [(term, 1.0)] = &*s.terms {
                    out.push((&s.field, term));
                }
            }
            ExtendedQuery::MultiTerm(m) => {
                if let Some(rewritten) = global.extended_rewrite(&format!("{m:?}")) {
                    push_keys(rewritten, global, out);
                }
            }
            _ => {}
        },
        _ => {}
    }
}

/// Replaces an expanded clause by the boolean it is rewritten to.
fn spell_out(c: &mut Clause, global: &GlobalStats) -> Result<()> {
    if let Some(clauses) = summed(c) {
        let mut sum = clauses.to_vec();
        for c in &mut sum {
            spell_out(c, global)?;
        }
        *c = Clause::Boolean(Box::new(BooleanQuery::new().with_should(sum)));
        return Ok(());
    }
    match c {
        Clause::Boost(b) if b.boost == 0.0 => {
            if let Clause::Term(t) = &*b.inner {
                *c = boosted_term(t.clone(), 0.0);
            }
        }
        Clause::Boost(b) => spell_out(&mut b.inner, global)?,
        Clause::Phrase(p) if p.terms.len() == 1 => *c = plain_terms(&p.field, &p.terms),
        Clause::MultiPhrase(m) if m.term_arrays.len() == 1 => {
            *c = plain_terms(&m.field, &m.term_arrays.concat());
        }
        Clause::Fuzzy(q) => {
            if let Some(e) = global.fuzzy(q) {
                *c = blended_terms(&blended_expansion(&q.field, e)?, global);
            }
        }
        Clause::Extended(e) => match &**e {
            ExtendedQuery::Blended(b) if blends_to_boolean(b) => {
                *c = blended_terms(b, global);
            }
            ExtendedQuery::Synonym(s) => {
                if let [(term, 1.0)] = &*s.terms {
                    *c = plain_terms(&s.field, std::slice::from_ref(term));
                }
            }
            ExtendedQuery::MultiTerm(m) => {
                if let Some(rewritten) = global.extended_rewrite(&format!("{m:?}")) {
                    *c = rewritten.clone();
                    spell_out(c, global)?;
                }
            }
            _ => {}
        },
        _ => {}
    }
    Ok(())
}

/// What a phrase of one position or a synonym of one term is rewritten to.
fn plain_terms(field: &str, terms: &[Vec<u8>]) -> Clause {
    let terms = terms
        .iter()
        .map(|t| Clause::Term(TermQuery::new(field, t.clone())));
    Clause::Boolean(Box::new(
        BooleanQuery::new().with_should(terms.collect::<Vec<_>>()),
    ))
}

/// `BlendedTermQuery.rewrite` with `BOOLEAN_REWRITE`: each term scores with
/// the largest `docFreq` and the summed `totalTermFreq`.
fn blended_terms(q: &BlendedTermQuery, global: &GlobalStats) -> Clause {
    let (mut df, mut ttf) = (0i64, 0i64);
    for (field, term, _) in &q.terms {
        if let Some(stats) = global.term(field, term) {
            df = df.max(stats.doc_freq);
            ttf = ttf.wrapping_add(stats.total_term_freq);
        }
    }
    let terms = q.terms.iter().map(|(field, term, boost)| {
        let term = TermQuery::new(field.clone(), term.clone())
            .with_doc_freq(df)
            .with_total_term_freq(ttf);
        boosted_term(term, *boost)
    });
    Clause::Boolean(Box::new(
        BooleanQuery::new().with_should(terms.collect::<Vec<_>>()),
    ))
}

/// `BoostQuery.rewrite` of a term: with a boost of 0 it is a constant, which a
/// scoring clause on the same term does not merge with.
fn boosted_term(term: TermQuery, boost: f32) -> Clause {
    let term = Clause::Term(term);
    match boost {
        1.0 => term,
        0.0 => ConstantScoreQuery::new(term, 0.0).into(),
        _ => Clause::Boost(Box::new(BoostQuery::new(term, boost))),
    }
}
