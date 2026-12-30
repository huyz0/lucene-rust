#![cfg(test)]
use super::*;
use crate::collector::TopDocsCollector;

/// The threshold answers exactly what computing the score does, across
/// weights, minima and `x` values on both sides of it -- including its
/// own bits and their neighbours.
#[test]
fn min_competitive_x_is_the_score_comparison() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let unit = |v: u64| (v >> 40) as f32 / (1u64 << 24) as f32;
    for _ in 0..2_000 {
        let weight = unit(next()) * 12.0 + 0.01;
        let min = unit(next()) * weight * 1.1;
        let t = min_competitive_x(weight, min);
        let mut xs: Vec<f32> = (0..20).map(|_| unit(next()) * 50.0).collect();
        if let Some(t) = t {
            xs.extend([t, f32::from_bits(t.to_bits() + 1)]);
            if t > 0.0 {
                xs.push(f32::from_bits(t.to_bits() - 1));
            }
        }
        for x in xs {
            let want = weight - weight / (1.0 + x) >= min;
            assert_eq!(
                t.is_some_and(|t| x >= t),
                want,
                "w {weight} min {min} x {x}"
            );
        }
    }
    assert_eq!(
        min_competitive_x(2.0, 3.0),
        None,
        "above the score's ceiling"
    );
    assert_eq!(min_competitive_x(2.0, 0.0), Some(0.0));
}
use lucene_codecs::field_infos::{
    DocValuesSkipIndexType, DocValuesType, FieldInfo, FieldInfos, IndexOptions, VectorEncoding,
    VectorSimilarityFunction,
};
use lucene_codecs::postings::{DocInput, PosInput};
use lucene_codecs::postings_writer::{write_single_field, FieldPostingsInput, TermPostings};

const SEG_ID: [u8; 16] = [11u8; 16];

/// Keeps every hit, and asks for no pruning.
#[derive(Default)]
struct AllHits(Vec<(i32, f32)>);
impl ScoringCollector for AllHits {
    fn collect(&mut self, doc_id: i32, score: f32) {
        self.0.push((doc_id, score));
    }
}

/// `score_phrase` over freshly written postings agrees with scoring every
/// document by hand from its token list: the same documents with the
/// same scores for exact and sloppy phrases, for a phrase longer than the
/// eight-slice stack array, and -- through a small top-k collector, whose
/// threshold drives the `maxFreq` pre-check -- the same top hits.
#[test]
fn score_phrase_agrees_with_a_brute_force_count() {
    agrees_with_a_brute_force_count(
        20,
        4, // few terms, so phrases match often
        4,
        &[
            (vec![0, 1], 0),
            (vec![2, 2], 0),
            (vec![3, 1, 0], 1),
            (vec![0, 1, 2, 3, 0, 1, 2, 3, 0], 0), // nine terms: past the stack array
            (vec![1, 3], 2),
        ],
    );
}

/// Short documents, where a pair's terms mostly occur once each (the
/// in-place path of `score_phrase`), with skewed term frequencies so the
/// rarer term leads from either slot of the phrase: the same documents and
/// scores as the brute force, exact and sloppy, repeated terms included.
#[test]
fn a_pair_of_terms_occurring_once_scores_like_the_brute_force_count() {
    agrees_with_a_brute_force_count(
        3,
        8,
        6, // tokens 5, 6 and 7 all read as term 5, the most frequent
        &[
            (vec![0, 5], 0),
            (vec![5, 0], 0),
            (vec![1, 2], 0),
            (vec![2, 1], 1),
            (vec![5, 3], 2),
            (vec![4, 4], 1),
            (vec![5, 5], 0),
        ],
    );
}

/// `score_phrase` over postings written from `docs` random documents of
/// `doc_len` tokens (`draw` values folded into `vocab` terms) against
/// scoring each document by hand, for every `(phrase, slop)`.
fn agrees_with_a_brute_force_count(
    doc_len: usize,
    draw: u64,
    vocab: usize,
    phrases: &[(Vec<usize>, u32)],
) {
    let mut x = 0x5EED_1234_ABCD_9876u64;
    let docs: Vec<Vec<usize>> = (0..600)
        .map(|_| {
            (0..doc_len)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    ((x % draw) as usize).min(vocab - 1)
                })
                .collect()
        })
        .collect();
    let names: Vec<Vec<u8>> = (0..vocab).map(|t| format!("w{t}").into_bytes()).collect();
    let terms: Vec<TermPostings> = (0..vocab)
        .map(|t| {
            let mut tp = TermPostings {
                term: names[t].clone(),
                ..Default::default()
            };
            for (d, toks) in docs.iter().enumerate() {
                let pos: Vec<i32> = toks
                    .iter()
                    .enumerate()
                    .filter(|(_, &w)| w == t)
                    .map(|(p, _)| p as i32)
                    .collect();
                if !pos.is_empty() {
                    tp.docs.push((d as i32, pos.len() as i32));
                    tp.positions.push(pos);
                }
            }
            tp
        })
        .collect();
    let input = FieldPostingsInput {
        field_number: 0,
        index_options: IndexOptions::DocsAndFreqsAndPositions,
        doc_count: docs.len() as i32,
        has_payloads: false,
        terms: &terms,
    };
    let out = write_single_field(&input, &SEG_ID, "").unwrap();
    let fis = FieldInfos {
        fields: vec![FieldInfo {
            name: "body".into(),
            number: 0,
            store_term_vectors: false,
            omit_norms: true,
            store_payloads: false,
            soft_deletes_field: false,
            parent_field: false,
            index_options: IndexOptions::DocsAndFreqsAndPositions,
            doc_values_type: DocValuesType::None,
            doc_values_skip_index_type: DocValuesSkipIndexType::None,
            doc_values_gen: -1,
            attributes: Vec::new(),
            point_dimension_count: 0,
            point_index_dimension_count: 0,
            point_num_bytes: 0,
            vector_dimension: 0,
            vector_encoding: VectorEncoding::Float32,
            vector_similarity_function: VectorSimilarityFunction::Euclidean,
        }],
    };
    let fields = blocktree::open(
        &out.tim,
        &out.tip,
        &out.tmd,
        &fis,
        &SEG_ID,
        "",
        docs.len() as i32,
    )
    .unwrap();
    let field = fields.field("body").unwrap();
    let doc_in = DocInput::open(&out.doc, &SEG_ID, "").unwrap();
    let pos_in = PosInput::open(&out.pos, &SEG_ID, "").unwrap();
    let weight = 1.5f32;

    for (phrase, slop) in phrases.iter().cloned() {
        let phrase_terms: Vec<Vec<u8>> = phrase.iter().map(|&t| names[t].clone()).collect();
        let repeats = sloppy_phrase::PhraseRepeats::for_phrase(&phrase_terms);
        let open = || {
            phrase_terms
                .iter()
                .map(|t| {
                    let c = field.lazy_positions(t, &doc_in, &pos_in).unwrap().unwrap();
                    let df = field.seek_exact(t).unwrap().doc_freq as i64;
                    (c, df)
                })
                .collect::<Vec<_>>()
        };
        // Brute force: each document's positions per phrase slot, then
        // the same frequency functions the scorer uses.
        let mut want: Vec<(i32, f32)> = Vec::new();
        for (d, toks) in docs.iter().enumerate() {
            let per_slot: Vec<Vec<i32>> = phrase
                .iter()
                .map(|&t| {
                    toks.iter()
                        .enumerate()
                        .filter(|(_, &w)| w == t)
                        .map(|(p, _)| p as i32)
                        .collect()
                })
                .collect();
            if per_slot.iter().any(|p| p.is_empty()) {
                continue;
            }
            let slices: Vec<&[i32]> = per_slot.iter().map(|p| p.as_slice()).collect();
            let freq = if slop == 0 {
                crate::phrase_freq_exact(&slices) as f32
            } else {
                sloppy_phrase::sloppy_phrase_freq(&slices, &repeats, slop)
            };
            if freq > 0.0 {
                let norm = similarity::UNNORMED_NORM_INVERSE;
                want.push((d as i32, similarity::do_score(weight, freq, norm)));
            }
        }
        let mut all = AllHits::default();
        score_phrase(open(), weight, slop, &repeats, None, None, &mut all).unwrap();
        assert_eq!(all.0, want, "phrase {phrase:?} slop {slop}");

        // A threshold of one hit (clamped to the five kept), so pruning
        // (and the `maxFreq` check) starts once five hits are held.
        let mut top = TopDocsCollector::with_total_hits_threshold(5, 1);
        score_phrase(open(), weight, slop, &repeats, None, None, &mut top).unwrap();
        let mut ranked = want.clone();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        ranked.truncate(5);
        let got: Vec<(i32, f32)> = top.top_docs().iter().map(|h| (h.doc_id, h.score)).collect();
        assert_eq!(got, ranked, "top-5, phrase {phrase:?} slop {slop}");
    }
}

/// A term's positions in one document, counting how many are read.
struct FakeLeg {
    positions: Vec<i32>,
    read: usize,
    slot: usize,
}

impl ExactLeg for FakeLeg {
    fn freq(&self) -> i32 {
        self.positions.len() as i32
    }
    fn next_position(&mut self) -> Result<i32> {
        self.read += 1;
        Ok(self.positions[self.read - 1])
    }
    fn slot(&self) -> usize {
        self.slot
    }
}

fn legs(positions: &[&[i32]]) -> Vec<FakeLeg> {
    positions
        .iter()
        .enumerate()
        .map(|(slot, p)| FakeLeg {
            positions: p.to_vec(),
            read: 0,
            slot,
        })
        .collect()
}

/// The lazy matcher counts what the buffered count does for 2 to 8 terms,
/// whichever term leads, for any offsets, and stops at the first match when asked.
#[test]
fn exact_phrase_freq_counts_like_the_buffered_count() {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for _ in 0..3_000 {
        let n = 2 + next(7) as usize;
        let len = 1 + next(40) as i32;
        let lists: Vec<Vec<i32>> = (0..n)
            .map(|_| {
                // Now and then a token repeated on its position.
                let mut p: Vec<i32> = (0..len)
                    .flat_map(|x| {
                        let times = [1, 0, 0, 1, 0, 0, 2, 0][next(8) as usize];
                        std::iter::repeat_n(x, times)
                    })
                    .collect();
                if p.is_empty() {
                    p.push(next(len as u64) as i32);
                }
                p
            })
            .collect();
        let slices: Vec<&[i32]> = lists.iter().map(Vec::as_slice).collect();
        let want = crate::phrase_freq_exact(&slices);
        let mut l = legs(&slices);
        // Any term may lead: rotate so the lead is not always slot 0.
        l.rotate_left(next(n as u64) as usize);
        let mut at = vec![(0, 0); n];
        assert_eq!(
            exact_phrase_freq(&mut l, &mut at, |s| s as i32, 0, false).unwrap(),
            want,
            "{lists:?}"
        );
        let mut l = legs(&slices);
        let first = exact_phrase_freq(&mut l, &mut at, |s| s as i32, 0, true).unwrap();
        assert_eq!(first, i32::from(want > 0), "{lists:?}");
        // Offsets: term `s` at `2 * s` matches the same positions spread out.
        let spread: Vec<Vec<i32>> = lists
            .iter()
            .enumerate()
            .map(|(s, p)| p.iter().map(|&x| x + s as i32).collect())
            .collect();
        let spread: Vec<&[i32]> = spread.iter().map(Vec::as_slice).collect();
        let mut l = legs(&spread);
        assert_eq!(
            exact_phrase_freq(&mut l, &mut at, |s| 2 * s as i32, 0, false).unwrap(),
            want
        );
    }
}

/// `ExactPhraseMatcher` stops once a term runs out of positions: a term
/// occurring once beside one occurring a thousand times reads a handful of
/// positions, where buffering both read all of them.
#[test]
fn exact_phrase_freq_stops_reading_once_a_term_runs_out() {
    let many: Vec<i32> = (0..1000).collect();
    for (rare, freq) in [(&[5][..], 1), (&[0][..], 0), (&[-3][..], 0)] {
        let mut l = legs(&[&many, rare]);
        // The rare term leads, as the conjunction orders it.
        l.swap(0, 1);
        let mut at = vec![(0, 0); 2];
        assert_eq!(
            exact_phrase_freq(&mut l, &mut at, |s| s as i32, 0, false).unwrap(),
            freq
        );
        let read: usize = l.iter().map(|l| l.read).sum();
        assert!(read <= 8, "{rare:?} read {read} positions");
    }
}

/// Two terms each in the document `BULK_PAIR_FREQ` times or more are read
/// whole and counted as the lazy walk counts them, for either lead and any
/// offsets.
#[test]
fn frequent_pair_reads_whole_lists_and_counts_the_same() {
    // "of the" in a long document: interleaved, with some phrase matches.
    let of: Vec<i32> = (0..40).map(|i| i * 7).collect();
    let the: Vec<i32> = (0..30).map(|i| i * 9 + 1).collect();
    let want = crate::phrase_freq_exact(&[&of, &the]);
    assert!(want > 0);
    for lead in 0..2 {
        let mut l = legs(&[&of, &the]);
        let mut at = vec![(0, 0); 2];
        assert_eq!(
            exact_phrase_freq(&mut l, &mut at, |s| s as i32, lead, false).unwrap(),
            want,
            "lead {lead}"
        );
        // `the` (shorter) whole; `of` only up to `the`'s last position, 262.
        assert_eq!(l[0].read, 39, "lead {lead}");
        assert_eq!(l[1].read, the.len(), "lead {lead}");
    }
    // The second term three positions after the first.
    let later: Vec<i32> = the.iter().map(|&p| p + 2).collect();
    let mut l = legs(&[&of, &later]);
    let mut at = vec![(0, 0); 2];
    assert_eq!(
        exact_phrase_freq(&mut l, &mut at, |s| 3 * s as i32, 0, false).unwrap(),
        want
    );
    // Asked only whether it occurs, the walk stays lazy.
    let mut l = legs(&[&of, &the]);
    assert_eq!(
        exact_phrase_freq(&mut l, &mut at, |s| s as i32, 0, true).unwrap(),
        1
    );
    assert!(l.iter().map(|l| l.read).sum::<usize>() < of.len() + the.len());
}

/// A frequent word paired with one whose positions cluster early in a long
/// document: the frequent word is read only as far as the other can match,
/// as the lazy walk reads it.
#[test]
fn frequent_pair_with_an_early_cluster_reads_only_the_start() {
    let early: Vec<i32> = (0..8).map(|i| i * 3).collect();
    let frequent: Vec<i32> = (0..10_000).map(|i| i * 2 + 1).collect();
    for (lists, offsets) in [
        ([&early, &frequent], [0, 1]),
        ([&frequent, &early], [0, -1]),
    ] {
        let want = lists[0]
            .iter()
            .filter(|&&p| lists[1].contains(&(p - offsets[0] + offsets[1])))
            .count() as i32;
        assert!(want > 0);
        let mut l = legs(&lists.map(Vec::as_slice));
        let mut at = vec![(0, 0); 2];
        let got = exact_phrase_freq(&mut l, &mut at, |s| offsets[s], 0, false).unwrap();
        assert_eq!(got, want);
        let read: usize = l.iter().map(|l| l.read).sum();
        assert!(read <= 8 + 13, "read {read} positions");
    }
}

/// A huge document's positions do not stay buffered after it is counted.
#[test]
fn frequent_pair_buffers_shrink_after_a_huge_document() {
    let n = (super::PAIR_POSITIONS_KEPT * 2) as i32;
    let a: Vec<i32> = (0..n).map(|i| 2 * i).collect();
    let b: Vec<i32> = (0..n).map(|i| 2 * i + 1).collect();
    let mut l = legs(&[&a, &b]);
    let mut at = vec![(0, 0); 2];
    assert_eq!(
        exact_phrase_freq(&mut l, &mut at, |s| s as i32, 0, false).unwrap(),
        n
    );
    super::PAIR_POSITIONS.with_borrow(|(pa, pb)| {
        assert!(pa.capacity() <= super::PAIR_POSITIONS_KEPT);
        assert!(pb.capacity() <= super::PAIR_POSITIONS_KEPT);
    });
}
