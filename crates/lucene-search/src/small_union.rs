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
        let end = base.saturating_add(win);
        for (d, c) in docs.iter_mut().zip(cursors.iter_mut()) {
            if *d < end {
                *d = c.into_window(base, end, &mut words).map_err(pe)?;
            }
        }
        // ARITH: `end - base <= WINDOW`.
        #[allow(clippy::arithmetic_side_effects)]
        {
            spanned += i64::from(end - base);
            found += words.iter().map(|w| i64::from(w.count_ones())).sum::<i64>();
        }
        for (w, word) in words.iter_mut().enumerate() {
            let mut bits = std::mem::take(word);
            while bits != 0 {
                // ARITH: w < WINDOW / 64 and the bit < 64, so the offset is
                // below WINDOW and base + offset below `end`.
                let doc = base + (w * 64) as i32 + bits.trailing_zeros() as i32;
                bits &= bits - 1;
                if left > 0 && live_docs.is_none_or(|l| l.get_doc(doc)) {
                    collector.collect(doc, 1.0);
                    left -= 1;
                }
            }
        }
    }
}
