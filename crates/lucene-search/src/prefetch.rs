//! I/O hints for a query over files read by range (`IndexInput.prefetch`,
//! as Lucene's `TermQuery` and `PhraseQuery` weights issue them): every
//! term's terms-dictionary block is announced before any is sought, then
//! every term's first postings bytes before any is read, so a cold query
//! waits for two round trips however many terms and segments it has. Over
//! files in memory or mapped nothing is done beyond a few map lookups.

use lucene_store::{is_external, is_prefetchable, is_resident, list_ahead, prefetch};

use crate::multi_segment::OpenSegment;
use crate::query::{BooleanQuery, Clause};
use crate::Result;

/// A term the query reads postings for, and whether positions too.
struct QueryTerm<'q> {
    field: &'q str,
    term: &'q [u8],
    positions: bool,
}

fn collect<'q>(query: &'q BooleanQuery, out: &mut Vec<QueryTerm<'q>>) {
    let clauses = query
        .must
        .iter()
        .chain(&query.filter)
        .chain(&query.should)
        .chain(&query.must_not);
    for clause in clauses {
        match clause {
            Clause::Term(t) => out.push(QueryTerm {
                field: &t.field,
                term: &t.term,
                positions: false,
            }),
            Clause::Phrase(p) => out.extend(p.terms.iter().map(|term| QueryTerm {
                field: &p.field,
                term,
                positions: true,
            })),
            Clause::Boolean(b) => collect(b, out),
            _ => {}
        }
    }
}

/// About what a document or a position takes in a posting list, at most.
const BYTES_PER_ENTRY: usize = 2;

/// Prefetches what `query`'s term and phrase clauses (nested booleans
/// included) read first in each of `segments`, where those files are read by
/// range: the terms-dictionary blocks, then the start of each posting list
/// (and position list for a phrase), as far as [`lucene_store::list_ahead`]
/// says.
///
/// # Errors
/// A page that could not be fetched, or a corrupt terms index.
pub fn prefetch_query(segments: &[OpenSegment<'_>], query: &BooleanQuery) -> Result<()> {
    prefetch_among(segments.iter(), query)
}

/// [`prefetch_query`] for some of a reader's segments.
pub(crate) fn prefetch_among<'s, 'd: 's>(
    segments: impl Iterator<Item = &'s OpenSegment<'d>> + Clone,
    query: &BooleanQuery,
) -> Result<()> {
    let mut terms = Vec::new();
    collect(query, &mut terms);
    if terms.is_empty() {
        return Ok(());
    }

    // Which (segment, term) pairs to look up postings for: those whose
    // terms-dictionary block was not resident. A term whose block is in
    // memory was read recently, and so most likely were its postings;
    // looking its postings up here would cost a second seek per term for
    // nothing. Where the terms file is not read by page there is no such
    // signal, and every term is looked up; nor is there one where a program's
    // own pager holds the postings: it may keep the terms in memory always.
    let mut cold = vec![true; segments.clone().count().saturating_mul(terms.len())];
    let mut ranges: Vec<&[u8]> = Vec::new();
    // Whether the terms files of each segment that it reads are in memory.
    let mut terms_there = Vec::with_capacity(segments.clone().count());
    for (s, segment) in segments.clone().enumerate() {
        let mut fields = terms.iter().filter_map(|t| segment.fields.field(t.field));
        let there = !fields.any(|field| is_prefetchable(field.terms_file()));
        terms_there.push(there);
        if there {
            continue;
        }
        let theirs = segment.doc_in.is_some_and(|d| is_external(d.bytes()));
        for (i, t) in terms.iter().enumerate() {
            if let Some(field) = segment.fields.field(t.field) {
                if is_prefetchable(field.terms_file()) {
                    match field.term_block(t.term)? {
                        Some(block) if !theirs && is_resident(block) => {
                            cold[s.saturating_mul(terms.len()).saturating_add(i)] = false;
                        }
                        Some(block) => ranges.push(block),
                        None => cold[s.saturating_mul(terms.len()).saturating_add(i)] = false,
                    }
                }
            }
        }
    }
    prefetch(&ranges)?;

    ranges.clear();
    let positions = terms.iter().any(|t| t.positions);
    for (s, segment) in segments.clone().enumerate() {
        let doc_in = segment.doc_in.filter(|d| is_prefetchable(d.bytes()));
        let pos_in = segment.pos_in.filter(|_| positions);
        let pos_in = pos_in.filter(|p| is_prefetchable(p.bytes()));
        if doc_in.is_none() && pos_in.is_none() {
            continue;
        }
        let doc_ahead = doc_in.map_or(1, |d| list_ahead(d.bytes()).max(1));
        let pos_ahead = pos_in.map_or(1, |p| list_ahead(p.bytes()).max(1));
        for (i, t) in terms.iter().enumerate() {
            if !cold[s.saturating_mul(terms.len()).saturating_add(i)] {
                continue;
            }
            let Some(field) = segment.fields.field(t.field) else {
                continue;
            };
            // A lookup is kept for the query's own only where the terms are in
            // memory: what a failed read left in their place must not be.
            let found = if terms_there.get(s) == Some(&true) {
                field.seek_ahead(t.term)?
            } else {
                field.seek_term_state(t.term)?
            };
            let Some(state) = found else {
                continue;
            };
            let (stats, meta) = (state.stats, state.meta);
            // From where the list starts, by its `entries` how far.
            let first = |bytes: &'_ [u8], fp: u64, entries: i64, ahead: usize| {
                let at = usize::try_from(fp).ok()?;
                let entries = usize::try_from(entries).unwrap_or(0);
                let len = entries.saturating_mul(BYTES_PER_ENTRY).clamp(1, ahead);
                let end = at.saturating_add(len).min(bytes.len());
                (at < end).then_some(at..end)
            };
            if meta.singleton_doc_id == -1 {
                if let Some(doc_in) = doc_in {
                    let bytes = doc_in.bytes();
                    if let Some(r) = first(
                        bytes,
                        meta.doc_start_fp,
                        i64::from(stats.doc_freq),
                        doc_ahead,
                    ) {
                        ranges.push(&bytes[r]);
                    }
                }
            }
            if t.positions {
                if let Some(pos_in) = pos_in {
                    let bytes = pos_in.bytes();
                    if let Some(r) =
                        first(bytes, meta.pos_start_fp, stats.total_term_freq, pos_ahead)
                    {
                        ranges.push(&bytes[r]);
                    }
                }
            }
        }
    }
    prefetch(&ranges)?;
    Ok(())
}
