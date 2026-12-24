//! A many-term constant-score rewrite materialized as one bit set.

use lucene_codecs::blocktree;
use lucene_codecs::postings::DocInput;
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::collector::ScoringCollector;
use crate::{Error, Result};

/// `MultiTermQueryConstantScoreBlendedWrapper` past 16 terms: every expanded
/// term's postings ORed into one segment-sized bit set (`DocIdSetBuilder`),
/// then iterated in doc-id order at `1.0` until the collector can take no
/// more, the remaining hits it still has to count counted by popcount.
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation)]
pub(crate) fn bitset_constant_score_union<C: ScoringCollector>(
    field_terms: &blocktree::FieldTerms,
    terms: &[(Vec<u8>, blocktree::SeekedTerm)],
    doc_in: &DocInput<'_>,
    live_docs: Option<&FixedBitSet>,
    max_doc: i32,
    collector: &mut C,
) -> Result<bool> {
    let pe = |e| -> Error { blocktree::Error::Postings(e).into() };
    let nwords = (max_doc as usize).div_ceil(64);
    let mut words = vec![0u64; nwords];
    let end = (nwords * 64).min(i32::MAX as usize) as i32;
    let mut reuse = None;
    for (term, seeked) in terms {
        if let Some(doc) = seeked.singleton_doc() {
            if let Some(w) = words.get_mut(doc as usize >> 6) {
                *w |= 1u64 << (doc & 63);
            }
            continue;
        }
        if seeked.stats.doc_freq <= 1 {
            if let Some(postings) = field_terms.postings_with_flags(
                term,
                Some(doc_in),
                lucene_codecs::postings::PostingsFlags::DocsOnly,
            )? {
                for &doc in &postings.docs {
                    if let Some(w) = words.get_mut(doc as usize >> 6) {
                        *w |= 1u64 << (doc & 63);
                    }
                }
            }
            continue;
        }
        let cursor = field_terms.reuse_postings_for(
            seeked,
            doc_in,
            lucene_codecs::postings::PostingsFlags::DocsOnly,
            &mut reuse,
        )?;
        cursor.next_doc().map_err(pe)?;
        cursor.into_window(0, end, &mut words).map_err(pe)?;
    }
    if let Some(live) = live_docs {
        for (w, l) in words.iter_mut().zip(live.words()) {
            *w &= *l;
        }
    }
    let mut wi = 0;
    while wi < nwords {
        let need = collector.constant_score_hits_needed();
        if need == Some(0) {
            break;
        }
        if let Some(need) = need {
            let c = u64::from(words[wi].count_ones());
            if c > 0
                && c <= need
                && collector.count_losing_hits(0, 1.0)
                && collector.count_losing_hits(c, 1.0)
            {
                wi += 1;
                continue;
            }
        }
        let mut bits = words[wi];
        while bits != 0 {
            let doc = (wi * 64) as i32 + bits.trailing_zeros() as i32;
            bits &= bits - 1;
            collector.collect(doc, 1.0);
            if collector.pruning_threshold().is_some_and(|s| s >= 1.0) {
                return Ok(true);
            }
        }
        wi += 1;
    }
    Ok(true)
}
