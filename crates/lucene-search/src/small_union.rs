use super::*;

/// The first `need` documents of the union of a few terms, in doc-id order,
/// each collected at `1.0`: `BooleanQuery(SHOULD terms)` under
/// `ConstantScoreQuery`, stopped as `ConstantScoreScorer` stops once the
/// collector can take nothing more. A window-at-a-time bitset union
/// (`BooleanScorer`'s shape), each term's bit-set blocks ORed in a word at a
/// time ([`lucene_codecs::postings::LazyDocsCursor::into_window`]), with
/// windows sized to the documents still needed so it reads little past the
/// `need`-th match.
pub(super) fn small_constant_score_union<C: ScoringCollector>(
    field_terms: &blocktree::FieldTerms,
    terms: &[(Vec<u8>, blocktree::SeekedTerm)],
    doc_in: &DocInput<'_>,
    live_docs: Option<&FixedBitSet>,
    need: u64,
    collector: &mut C,
) -> Result<bool> {
    use lucene_codecs::postings::NO_MORE_DOCS;
    let pe = |e| -> Error { blocktree::Error::Postings(e).into() };
    // A single posting list already has distinct, ordered doc IDs.
    // Without deletions its doc frequency counts every remaining hit.
    if let [(_, state)] = terms {
        if live_docs.is_none() && need > 1 {
            let mut cursor = field_terms.lazy_postings_for(
                state,
                doc_in,
                lucene_codecs::postings::PostingsFlags::DocsOnly,
            )?;
            let mut remaining = need.min(state.stats.doc_freq as u64);
            while remaining != 0 {
                if collector.count_losing_hits(remaining, 1.0) {
                    break;
                }
                let doc = cursor.next_doc().map_err(pe)?;
                if doc == NO_MORE_DOCS {
                    break;
                }
                collector.collect(doc, 1.0);
                remaining = remaining.saturating_sub(1);
            }
            return Ok(true);
        }
    }
    let mut cursors = Vec::with_capacity(terms.len());
    let mut docs = Vec::with_capacity(terms.len());
    for (_, seeked) in terms {
        let mut c = field_terms.lazy_postings_for(
            seeked,
            doc_in,
            lucene_codecs::postings::PostingsFlags::DocsOnly,
        )?;
        docs.push(c.next_doc().map_err(pe)?);
        cursors.push(c);
    }
    // A window of documents at a time, as `BooleanScorer` does: every term
    // marks its documents in the window's bits, then the bits are collected
    // in order -- deduplicated and sorted without a per-document scan of the
    // terms' heads.
    //
    // The window is sized to what is still needed rather than fixed at
    // `BooleanScorer`'s 4,096: a union of frequent terms finds its `need`
    // documents in the first few hundred doc ids, and every posting read past
    // them is wasted (a fixed window read `regexp body:t1[0-9]` two to three
    // times further than Lucene's document-at-a-time disjunction stops). The
    // first window is `need` documents long -- the union can hold at most one
    // match per doc id -- and each later one is stretched by the density the
    // windows so far showed.
    const WINDOW: i64 = 4096;
    let mut words = [0u64; (WINDOW / 64) as usize];
    let mut left = need;
    let (mut spanned, mut found) = (0i64, 0i64);
    loop {
        let base = docs.iter().copied().min().unwrap_or(NO_MORE_DOCS);
        if base == NO_MORE_DOCS || left == 0 {
            return Ok(true);
        }
        let want = i64::try_from(left).unwrap_or(WINDOW);
        // ARITH: `found <= spanned`, both bounded by the segment's doc count;
        // `want <= WINDOW` after the clamp, so the product stays small.
        #[allow(clippy::arithmetic_side_effects)]
        let win = {
            let want = want.min(WINDOW);
            let est = match (found, spanned) {
                (0, 0) => want,
                (0, _) => WINDOW,
                _ => want * spanned / found + want / 8,
            };
            ((est.clamp(64, WINDOW) + 63) & !63) as i32
        };
        // Align the window with the live-doc mask so the population
        // count and the density estimate both exclude deleted hits.
        let base = base & !63;
        let end = base.saturating_add(win);
        let window = &mut words[..win as usize / 64];
        for (d, c) in docs.iter_mut().zip(cursors.iter_mut()) {
            if *d < end {
                *d = c.into_window(base, end, window).map_err(pe)?;
            }
        }
        if let Some(live) = live_docs {
            retain_live(window, live, base as usize / 64);
        }
        // ARITH: `end - base <= WINDOW`.
        #[allow(clippy::arithmetic_side_effects)]
        {
            spanned += i64::from(end - base);
        }
        let mut hits = window
            .iter()
            .map(|w| u64::from(w.count_ones()))
            .sum::<u64>();
        found = found.saturating_add(hits as i64);
        for w in 0..window.len() {
            let mut bits = std::mem::take(&mut window[w]);
            if bits == 0 {
                continue;
            }
            // Every later tie loses on doc ID once the queue fills. Ask
            // once per nonempty word, including in the first window.
            if collector.count_losing_hits(hits.min(left), 1.0) {
                left = left.saturating_sub(hits);
                window[w..].fill(0);
                break;
            }
            hits = hits.saturating_sub(u64::from(bits.count_ones()));
            while bits != 0 {
                // ARITH: w < WINDOW / 64 and the bit < 64, so the offset is
                // below WINDOW and base + offset below `end`.
                let doc = base + (w * 64) as i32 + bits.trailing_zeros() as i32;
                bits &= bits - 1;
                collector.collect(doc, 1.0);
                left -= 1;
                if left == 0 {
                    return Ok(true);
                }
            }
        }
    }
}

/// The cutoff union only cares about document order. Start with the
/// longest posting list to avoid growing a large, mostly empty bitset
/// for an early singleton. Skip this pass when the bitset fits in 32 KiB.
pub(super) fn lead_with_frequent_term(terms: &mut [(Vec<u8>, blocktree::SeekedTerm)]) {
    if let Some((i, _)) = terms
        .iter()
        .enumerate()
        .max_by_key(|(_, (_, s))| s.stats.doc_freq)
    {
        terms.swap(0, i);
    }
}

/// Live documents in a word-aligned postings window. As with
/// `FixedBitSet::get_doc`, postings past a short mask are not live.
pub(super) fn retain_live(window: &mut [u64], live: &FixedBitSet, start_word: usize) {
    let mask = live.words().get(start_word..).unwrap_or_default();
    if mask.len() < window.len() {
        window[mask.len()..].fill(0);
    }
    for (word, &keep) in window.iter_mut().zip(mask) {
        *word &= keep;
    }
}

/// Whether [`super::cutoff_constant_score_union`] reads fewer postings than the
/// blended rewrite's bit set for a collector that needs `need` documents.
///
/// The bit set ORs every posting of all terms but the
/// [`crate::exec::multi_term::BOOLEAN_REWRITE_TERM_COUNT_THRESHOLD`] most frequent,
/// which stay lazy iterators read only as far as the hits reach. The cutoff
/// reads every term only below the `need`-th match. The union holds at least
/// the largest list, so for matches spread evenly that match lies within
/// `need / largest` of the doc-id space. Terms opened by both are not
/// counted; neither is the per-document cost of the collector, which both pay.
pub(super) fn cutoff_union_pays(terms: &[(Vec<u8>, blocktree::SeekedTerm)], need: u64) -> bool {
    let lazy = crate::exec::multi_term::BOOLEAN_REWRITE_TERM_COUNT_THRESHOLD;
    let mut dfs: Vec<u64> = terms
        .iter()
        .map(|(_, s)| u64::try_from(s.stats.doc_freq).unwrap_or(0))
        .collect();
    if dfs.len() <= lazy {
        return false;
    }
    dfs.select_nth_unstable_by(lazy, |a, b| b.cmp(a));
    let largest = dfs[..lazy].iter().copied().max().unwrap_or(0).max(1);
    let total: u128 = dfs.iter().map(|&d| u128::from(d)).sum();
    let ored: u128 = dfs[lazy..].iter().map(|&d| u128::from(d)).sum();
    total * u128::from(need) / u128::from(largest) < ored
}
