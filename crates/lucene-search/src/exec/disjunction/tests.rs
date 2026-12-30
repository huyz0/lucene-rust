#![cfg(test)]
use super::*;
use crate::exec::leaf::DocList;

/// `topList()` from the heap (more members than a linear queue keeps)
/// names exactly the members on the top's document -- the ones a scan
/// finds -- as the top moves through the members' documents.
#[test]
fn a_heaped_queue_lists_every_member_on_the_top_document() {
    // Twelve members, document lists overlapping in places.
    let lists: Vec<Vec<i32>> = (0..12)
        .map(|m| (0..40).filter(|d| (d + m) % (2 + m % 5) == 0).collect())
        .collect();
    let disis = || -> Vec<Disi<'static, DocList>> {
        lists
            .iter()
            .map(|l| Disi::new(Box::new(DocList::new(l.clone(), Vec::new()))))
            .collect()
    };
    let (mut heaped, mut scanned) = (disis(), disis());
    let mut heap = DisiQueue::for_disjunction(lists.len());
    assert!(!heap.linear);
    for i in 0..heaped.len() {
        heaped[i].doc = heaped[i].scorer.next_doc().unwrap();
        scanned[i].doc = heaped[i].doc;
        heap.push(&heaped, i);
    }
    let (mut got, mut steps) = (Vec::new(), 0);
    while let Some(top) = heap.top_of(&heaped) {
        let doc = heaped[top].doc;
        if doc == NO_MORE_DOCS {
            break;
        }
        heap.top_list(&heaped, &mut got);
        got.sort_unstable();
        let want: Vec<usize> = (0..scanned.len())
            .filter(|&i| scanned[i].doc == doc)
            .collect();
        assert_eq!(got, want, "doc {doc}");
        // Move every member on `doc` on, the top at a time, as
        // `nextDoc` does.
        let mut top = top;
        while heaped[top].doc == doc {
            heaped[top].doc = heaped[top].scorer.next_doc().unwrap();
            scanned[top].doc = heaped[top].doc;
            top = heap.update_top(&heaped);
        }
        steps += 1;
    }
    assert!(steps > 20, "{steps}");
    // An empty queue lists nothing.
    let empty = DisiQueue::for_disjunction(12);
    empty.top_list(&heaped, &mut got);
    assert!(got.is_empty());
}

fn lists() -> Vec<Vec<i32>> {
    (0..3)
        .map(|m: i32| {
            (0..20_000)
                .filter(|d| (d * 7 + m * 3) % (3 + m * 5) == 0 || d % 997 == m)
                .collect()
        })
        .collect()
}

fn disjunction(lists: &[Vec<i32>]) -> DisjunctionScorer<'static, DocList> {
    let subs = lists
        .iter()
        .map(|l| Box::new(DocList::new(l.clone(), Vec::new())))
        .collect();
    let mut d = DisjunctionScorer::new(subs, Combine::Sum, false);
    d.next_doc().unwrap();
    d
}

/// The window read ahead by `next_docs_unscored` lists exactly the documents a
/// document-at-a-time walk finds, whatever mixes of batches, `next_doc`, `advance` and
/// deleted documents come between.
#[test]
fn a_window_lists_the_documents_one_at_a_time_walk_finds() {
    use lucene_util::fixed_bit_set::FixedBitSet;
    let lists = lists();
    let mut want: Vec<i32> = lists.iter().flatten().copied().collect();
    want.sort_unstable();
    want.dedup();
    // Batches to the end.
    let mut d = disjunction(&lists);
    let mut got = Vec::new();
    let mut out = crate::bulk_scorer::DocScores::default();
    loop {
        d.next_docs_unscored(i32::MAX, None, &mut out).unwrap();
        if out.docs.is_empty() {
            break;
        }
        assert!(out.docs.len() <= super::super::NEXT_DOCS_BATCH);
        got.extend_from_slice(&out.docs);
    }
    assert_eq!(got, want);
    assert_eq!(d.doc_id(), NO_MORE_DOCS);
    // A bound, a step, a jump, then the rest; deleted documents skipped.
    let mut live = FixedBitSet::new(20_001);
    for i in 0..20_001 {
        if i % 5 != 0 {
            live.set(i);
        }
    }
    let mut d = disjunction(&lists);
    let mut got = Vec::new();
    d.next_docs_unscored(9000, Some(&live), &mut out).unwrap();
    got.extend_from_slice(&out.docs);
    let at = d.doc_id();
    assert_eq!(Some(&at), want.iter().find(|&&x| x > *got.last().unwrap()));
    let next = d.next_doc().unwrap();
    let jump = d.advance(next + 3000).unwrap();
    assert_eq!(Some(&jump), want.iter().find(|&&x| x >= next + 3000));
    d.next_docs_unscored(i32::MAX, Some(&live), &mut out)
        .unwrap();
    assert!(out.docs.iter().all(|&x| x % 5 != 0 && want.contains(&x)));
    let first = d.doc_id();
    let mut rest = vec![first];
    loop {
        let n = d.next_doc().unwrap();
        if n == NO_MORE_DOCS {
            break;
        }
        rest.push(n);
    }
    let last = *out.docs.last().unwrap();
    assert_eq!(
        rest,
        want.iter()
            .copied()
            .filter(|&x| x > last)
            .collect::<Vec<_>>()
    );
}

/// A scored window's documents and scores are those a one-document-at-a-time walk finds.
#[test]
fn a_scored_window_scores_as_the_walk_does() {
    let lists = lists();
    let scored = |on: bool| {
        let subs = lists
            .iter()
            .enumerate()
            .map(|(m, l)| {
                let scores = l
                    .iter()
                    .map(|d| 0.25 + ((d * (m as i32 + 3)) % 17) as f32 * 0.37)
                    .collect();
                Box::new(DocList::new(l.clone(), scores))
            })
            .collect();
        let mut d = DisjunctionScorer::new(subs, Combine::Sum, on);
        d.next_doc().unwrap();
        d
    };
    let mut walk = scored(true);
    let mut want = Vec::new();
    while walk.doc_id() != NO_MORE_DOCS {
        want.push((walk.doc_id(), walk.score().unwrap()));
        walk.next_doc().unwrap();
    }
    let mut batched = scored(true);
    let mut got = Vec::new();
    let mut out = crate::bulk_scorer::DocScores::default();
    loop {
        batched
            .next_docs_and_scores(i32::MAX, None, &mut out)
            .unwrap();
        if out.docs.is_empty() {
            break;
        }
        got.extend(out.docs.iter().copied().zip(out.scores.iter().copied()));
    }
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(&want) {
        assert_eq!(g.0, w.0);
        assert_eq!(g.1.to_bits(), w.1.to_bits(), "doc {}", g.0);
    }
    // Stepping with `next_doc` and `score` in the middle of a window reads the same scores.
    let mut mixed = scored(true);
    mixed
        .next_docs_and_scores(i32::MAX, None, &mut out)
        .unwrap();
    let at = mixed.doc_id();
    let k = want.iter().position(|w| w.0 == at).unwrap();
    assert_eq!(mixed.score().unwrap().to_bits(), want[k].1.to_bits());
    assert_eq!(mixed.next_doc().unwrap(), want[k + 1].0);
    assert_eq!(mixed.score().unwrap().to_bits(), want[k + 1].1.to_bits());
    let target = want[k + 900].0;
    assert_eq!(mixed.advance(target).unwrap(), target);
    assert_eq!(mixed.score().unwrap().to_bits(), want[k + 900].1.to_bits());
}

/// A match-only pass (a count) lists a dense disjunction through its windows
/// -- a word at a time -- and one sparse for its segment a document at a
/// time, where a window would hold a few documents; both list exactly what
/// stepping finds.
#[test]
fn a_count_reads_a_dense_disjunctions_windows_and_steps_a_sparse_one() {
    use crate::collector::ScoringCollector;
    use crate::exec::bulk::Bulk;
    use crate::exec::Mode;
    use lucene_util::fixed_bit_set::FixedBitSet;
    #[derive(Default)]
    struct Docs(Vec<i32>);
    impl ScoringCollector for Docs {
        fn collect(&mut self, doc: i32, score: f32) {
            assert_eq!(score, 0.0);
            self.0.push(doc);
        }
    }
    const MAX: i32 = 300_000;
    let dense: Vec<Vec<i32>> = (0..3)
        .map(|m: i32| (0..MAX).filter(|d| (d + m) % (2 + m) == 0).collect())
        .collect();
    let mut live = FixedBitSet::new(MAX as usize);
    for i in 0..MAX as usize {
        if i % 9 != 0 {
            live.set(i);
        }
    }
    for (lists, windows) in [(dense, true), (lists(), false)] {
        let mut d = disjunction(&lists);
        // Not told its segment's size: Java's windows.
        assert!(d.prefers_unscored_batches());
        // The density rule is relative: the same clauses are dense in a
        // segment of at most 128 times their cost.
        let cost = i32::try_from(d.cost()).unwrap();
        let edge = cost * UNSCORED_WINDOWS_DENSITY_INVERSE;
        d.set_segment_max_doc(edge);
        assert!(d.prefers_unscored_batches());
        d.set_segment_max_doc(edge + UNSCORED_WINDOWS_DENSITY_INVERSE);
        assert!(!d.prefers_unscored_batches());
        // The sparse lists in a segment 1,000 times their reach.
        d.set_segment_max_doc(if windows { MAX } else { 20_000_000 });
        assert_eq!(d.prefers_unscored_batches(), windows);
        let mut want: Vec<i32> = lists.iter().flatten().copied().collect();
        want.sort_unstable();
        want.dedup();
        want.retain(|&x| live.get_doc(x));
        let mut bulk = Bulk::Scorer(Box::new(d), 0.0);
        let mut got = Docs::default();
        let next = bulk
            .score(Mode::NoScores, Some(&live), &mut got, 0, NO_MORE_DOCS)
            .unwrap();
        assert_eq!(next, NO_MORE_DOCS);
        assert_eq!(got.0, want);
    }
}

/// **Members that mark their own matches fill the same window.** A window
/// starts on a word when unscored, so a member reading blocks into bits
/// (`PostingsEnum.intoBitSet`) marks straight into it: the documents
/// listed are those of a document-at-a-time walk, from a current
/// document inside a word, with deletions and a jump between batches.
#[test]
fn members_marking_their_own_bits_list_what_a_walk_finds() {
    use lucene_util::fixed_bit_set::FixedBitSet;
    /// A list that marks its matches a word-aligned window at a time.
    struct Marking(DocList, std::rc::Rc<std::cell::Cell<usize>>);
    impl Scorer for Marking {
        fn doc_id(&self) -> i32 {
            self.0.doc_id()
        }
        fn next_doc(&mut self) -> Result<i32> {
            self.0.next_doc()
        }
        fn advance(&mut self, target: i32) -> Result<i32> {
            self.0.advance(target)
        }
        fn cost(&self) -> i64 {
            self.0.cost()
        }
        fn score(&mut self) -> Result<f32> {
            Ok(0.0)
        }
        fn max_score(&mut self, _up_to: i32) -> Result<f32> {
            Ok(0.0)
        }
        fn fill_filter_bits(&mut self, min: i32, end: i32, words: &mut [u64]) -> Result<bool> {
            let base = min & !63;
            let mut d = if self.0.doc_id() < min {
                self.0.advance(min)?
            } else {
                self.0.doc_id()
            };
            while d < end {
                let at = (d - base) as usize;
                words[at >> 6] |= 1 << (at & 63);
                d = self.0.next_doc()?;
            }
            self.1.set(self.1.get() + 1);
            Ok(true)
        }
    }
    let lists = lists();
    let mut want: Vec<i32> = lists.iter().flatten().copied().collect();
    want.sort_unstable();
    want.dedup();
    let filled = std::rc::Rc::new(std::cell::Cell::new(0));
    let build = || {
        let subs: Vec<Box<dyn Scorer>> = lists
            .iter()
            .enumerate()
            .map(|(i, l)| -> Box<dyn Scorer> {
                let list = DocList::new(l.clone(), Vec::new());
                if i == 1 {
                    Box::new(list)
                } else {
                    Box::new(Marking(list, filled.clone()))
                }
            })
            .collect();
        DisjunctionScorer::new(subs, Combine::Sum, false)
    };
    let mut live = FixedBitSet::new(20_001);
    for i in 0..20_001 {
        if i % 5 != 0 {
            live.set(i);
        }
    }
    let mut out = crate::bulk_scorer::DocScores::default();
    let rest = |d: &mut DisjunctionScorer<'_, dyn Scorer>, live: Option<&FixedBitSet>| {
        let mut out = crate::bulk_scorer::DocScores::default();
        let mut got = Vec::new();
        loop {
            d.next_docs_unscored(i32::MAX, live, &mut out).unwrap();
            if out.docs.is_empty() {
                return got;
            }
            got.extend_from_slice(&out.docs);
        }
    };
    let expect = |from: i32, live: Option<&FixedBitSet>| -> Vec<i32> {
        want.iter()
            .copied()
            .filter(|&x| x >= from && live.is_none_or(|l| l.get(x as usize)))
            .collect()
    };
    for (start, live) in [(0, None), (101, None), (101, Some(&live))] {
        // From a document inside a word to the end.
        let mut d = build();
        d.advance(start).unwrap();
        assert_eq!(rest(&mut d, live), expect(start, live));
        // A bounded batch, then a jump to a document inside a word.
        let mut d = build();
        d.advance(start).unwrap();
        d.next_docs_unscored(7000, live, &mut out).unwrap();
        assert_eq!(out.docs, expect(start, live)[..out.docs.len()]);
        let target = d.doc_id() + 1234;
        d.advance(target).unwrap();
        assert_eq!(rest(&mut d, live), expect(target, live));
    }
    assert!(filled.get() > 4, "members marked their own windows");
}
