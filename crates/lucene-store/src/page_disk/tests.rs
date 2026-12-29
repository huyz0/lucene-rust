#![cfg(test)]
// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]
use super::*;

fn key(s: &str) -> Arc<str> {
    Arc::from(s)
}

#[test]
fn pages_round_trip_through_slots_and_clock_spares_referenced_and_pinned_ones() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-clock");
    // Pages of 4 KiB: slots of 4 KiB and 8 KiB (a page plus overhead),
    // under a budget of 16 KiB.
    let d = DiskTier::open(&tmp.path().join("t"), 4 * 4096, 4096, 1).unwrap();
    assert_eq!(d.class_len, [4096, 8192]);
    let (a, b) = (key("a"), key("b"));
    d.put(&a, 0, &[1; 100]);
    d.pin("a");
    d.put(&a, 1, &[2; 4096]);
    d.put(&b, 0, &[3; 4097]);
    assert_eq!(d.used(), 100 + 4096 + 4097);
    assert_eq!(d.footprint(), 4096 * 2 + 8192);
    assert_eq!(&d.get(&a, 1).unwrap()[..], &[2; 4096][..]);
    assert_eq!(&d.get(&b, 0).unwrap()[..], &[3; 4097][..]);
    // Full: CLOCK skips the pinned pages of `a` and evicts `b`'s page,
    // whose 8 KiB then hold two small pages.
    d.put(&b, 1, &[4; 10]);
    d.put(&b, 2, &[5; 10]);
    assert!(d.contains(&a, 0) && d.contains(&a, 1));
    assert!(!d.contains(&b, 0) && d.contains(&b, 1) && d.contains(&b, 2));
    assert_eq!(d.footprint(), 4 * 4096);
    // A pinned page still gets a slot, past the budget, evicting what
    // it can first; an unpinned one does not when only pinned remain.
    d.put(&a, 2, &[6; 10]);
    d.put(&a, 3, &[7; 10]);
    d.put(&a, 4, &[8; 10]);
    assert!(d.contains(&a, 2) && d.contains(&a, 3) && d.contains(&a, 4));
    assert!(!d.contains(&b, 1) && !d.contains(&b, 2));
    d.put(&b, 3, &[9; 10]);
    assert!(!d.contains(&b, 3), "every slot pinned");
    // A second put of a cached page is a no-op; an oversized one too.
    d.put(&a, 0, &[9; 100]);
    assert_eq!(&d.get(&a, 0).unwrap()[..], &[1; 100][..]);
    d.put(&b, 4, &vec![0; 9000]);
    assert!(!d.contains(&b, 4));
    assert!(d.get(&b, 99).is_none() && d.get(&key("z"), 0).is_none());
    d.forget_prefix("a");
    assert_eq!((d.used(), d.footprint()), (0, 0));
    d.put(&b, 5, &[7; 10]);
    assert_eq!(&d.get(&b, 5).unwrap()[..], &[7; 10][..]);
    assert!(d.metadata_bytes() > 0);
}

#[test]
fn small_pages_take_small_slots_and_freed_space_is_released() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-classes");
    let root = tmp.path().join("t");
    // 256 KiB pages: classes 4 KiB to 256 KiB, then 260 KiB (a page
    // plus a decoder's overhead).
    let d = DiskTier::open(&root, 1 << 30, 256 << 10, 1).unwrap();
    assert_eq!(d.class_len.len(), 8);
    assert_eq!(*d.class_len.last().unwrap(), (256 + 4) << 10);
    // More classes than a slot id has bits for are refused.
    assert!(DiskTier::open(&tmp.path().join("big"), 1 << 30, 128 << 20, 1).is_err());
    let k = key("f");
    d.put(&k, 0, &[1; 100]);
    d.put(&k, 1, &[2; 20_000]);
    d.put(&k, 2, &vec![3; 256 << 10]);
    d.put(&k, 3, &vec![5; (256 << 10) + 1]);
    assert_eq!(d.footprint(), 4096 + 32_768 + (256 << 10) + (260 << 10));
    assert_eq!(&d.get(&k, 1).unwrap()[..], &[2; 20_000][..]);
    assert_eq!(&d.get(&k, 2).unwrap()[..], &vec![3; 256 << 10][..]);
    d.forget_prefix("f");
    assert_eq!(d.footprint(), 0);
    // On Linux the freed slots' blocks go back to the filesystem.
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        let blocks: u64 = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().metadata().unwrap().blocks())
            .sum();
        assert!(blocks * 512 < 64 << 10, "{blocks} blocks still allocated");
    }
    // A freed slot is reused by its class.
    d.put(&k, 0, &[4; 100]);
    assert_eq!(&d.get(&k, 0).unwrap()[..], &[4; 100][..]);
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 4);
}

#[test]
fn a_page_that_cannot_fit_evicts_nothing() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-nofit");
    // 4 KiB pages under a 16 KiB budget: 8 KiB pinned, two small pages.
    let d = DiskTier::open(&tmp.path().join("t"), 4 * 4096, 4096, 1).unwrap();
    let (a, b) = (key("a"), key("b"));
    d.pin("a");
    d.put(&a, 0, &[1; 4097]);
    d.put(&b, 0, &[2; 10]);
    d.put(&b, 1, &[3; 10]);
    assert_eq!(d.footprint(), 4 * 4096);
    // A second 8 KiB pinned page fits only past the budget; then an
    // unpinned 8 KiB page could not fit even with both small pages
    // gone, so they stay.
    d.put(&a, 1, &[4; 4097]);
    assert!(d.contains(&a, 1));
    d.put(&key("c"), 0, &[5; 4097]);
    assert!(!d.contains(&key("c"), 0));
    d.forget_prefix("a");
    assert_eq!(lock_ignoring_poison(&d.state).held, 0);
    d.put(&key("c"), 0, &[5; 4097]);
    assert!(d.contains(&key("c"), 0));
}

#[test]
fn many_pages_cost_a_few_bytes_each_and_few_files() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-many");
    let d = DiskTier::open(&tmp.path().join("t"), 20_000 * 8192, 4096, 1).unwrap();
    let k = key("f");
    for p in 0..10_000u64 {
        d.put(&k, p, &[p as u8; 16]);
    }
    // 24-byte slots, 4-byte ring and page entries, plus vector growth
    // slack.
    assert!(d.metadata_bytes() < 10_000 * 56, "{}", d.metadata_bytes());
    assert_eq!(std::fs::read_dir(tmp.path().join("t")).unwrap().count(), 3);
    assert_eq!(&d.get(&k, 9_999).unwrap()[..], &[(9_999u64) as u8; 16][..]);
}

#[test]
fn a_failed_write_frees_its_slot_and_a_forgotten_file_is_not_published() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-fail");
    let root = tmp.path().join("t");
    let d = DiskTier::open(&root, 8 * 4096, 4096, 1).unwrap();
    let k = key("f");
    d.put(&k, 0, &[1; 10]);
    // Slab files gone and their directory replaced by a file: new slabs
    // cannot be created.
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::write(&root, b"x").unwrap();
    lock_ignoring_poison(&d.slabs)
        .iter_mut()
        .for_each(Vec::clear);
    d.put(&k, 1, &[2; 10]);
    assert!(!d.contains(&k, 1));
    assert!(d.get(&k, 0).is_none(), "unreadable slab is a miss");
    assert!(!d.contains(&k, 0), "and dropped, so it is cached again");
    assert_eq!(d.used(), 0);
    assert!(DiskTier::open(&root.join("sub"), 1, 4096, 1).is_err());
    assert!(DiskTier::open(&tmp.path().join("u"), 1, usize::MAX, 1).is_err());
}

#[test]
fn a_page_counts_its_reads_and_a_peek_counts_none() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-hits");
    let d = DiskTier::open(&tmp.path().join("t"), 8 * 4096, 4096, 1).unwrap();
    let (a, b) = (key("a/1"), key("b/1"));
    d.put(&a, 0, &[1; 10]);
    d.put(&a, 1, &[2; 20]);
    d.put(&b, 0, &[3; 30]);
    for _ in 0..3 {
        d.get(&a, 0).unwrap();
    }
    d.get(&a, 1).unwrap();
    assert_eq!(&d.peek(&a, 0).unwrap()[..], &[1; 10][..]);
    assert!(d.peek(&a, 7).is_none() && d.peek(&key("z"), 0).is_none());
    let hot = d.resident(&["a/"], 10).remove(0);
    let seen: Vec<(u64, u32, u8)> = hot.iter().map(|p| (p.page, p.len, p.hits)).collect();
    assert_eq!(
        seen,
        [(0, 10, 3), (1, 20, 1)],
        "hottest first, a peek is no read"
    );
    assert!(hot.iter().all(|p| &*p.key == "a/1"));
    assert_eq!(d.resident(&["a/"], 1)[0].len(), 1, "bounded by the limit");
    assert_eq!(d.resident(&["b/"], 10)[0].len(), 1);
    assert!(d.resident(&["c/"], 10)[0].is_empty());
}

#[test]
fn reads_count_up_to_a_ceiling_and_a_reused_slot_starts_over() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-ceiling");
    let d = DiskTier::open(&tmp.path().join("t"), 4096, 4096, 1).unwrap();
    let (a, b) = (key("a"), key("b"));
    d.put(&a, 0, &[1; 10]);
    for _ in 0..300 {
        d.get(&a, 0).unwrap();
    }
    assert_eq!(d.resident(&["a"], 1)[0][0].hits, u8::MAX);
    d.forget_prefix("a");
    d.put(&b, 0, &[2; 10]);
    assert_eq!(
        d.resident(&["b"], 1)[0][0].hits,
        0,
        "a new page starts uncounted"
    );
}

#[test]
fn several_prefixes_are_listed_in_one_pass_each_with_its_own_limit() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-prefixes");
    let d = DiskTier::open(&tmp.path().join("t"), 8 * 4096, 4096, 1).unwrap();
    for (k, pages) in [("a/1", 3), ("b/1", 2), ("c/1", 1)] {
        for p in 0..pages {
            d.put(&key(k), p, &[1; 10]);
        }
    }
    d.get(&key("a/1"), 2).unwrap();
    let listed = d.resident(&["a/", "b/", "z/"], 2);
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].iter().map(|p| p.page).collect::<Vec<_>>(), [2, 0]);
    assert_eq!(listed[1].len(), 2);
    assert!(listed[2].is_empty(), "c/ was not asked for");
}

#[test]
fn a_file_matching_nested_or_repeated_prefixes_is_listed_under_the_first_asked() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-nested");
    let d = DiskTier::open(&tmp.path().join("t"), 16 * 4096, 4096, 1).unwrap();
    for k in ["ab/1", "a/2", "b/3", "é/4"] {
        d.put(&key(k), 0, &[1; 10]);
    }
    let names = |l: &Vec<Resident>| l.iter().map(|p| p.key.to_string()).collect::<Vec<_>>();
    // `ab/` is asked before `a`: `ab/1` goes to it, `a/2` to the shorter.
    let listed = d.resident(&["ab/", "a", "ab/", "é", "b/"], 10);
    assert_eq!(names(&listed[0]), ["ab/1"]);
    assert_eq!(names(&listed[1]), ["a/2"]);
    assert!(listed[2].is_empty(), "a repeated prefix is the first one's");
    assert_eq!(names(&listed[3]), ["é/4"], "a multi-byte prefix matches");
    assert_eq!(names(&listed[4]), ["b/3"]);
    // `a` first: it takes `ab/1` as well, the longer prefix gets nothing.
    let listed = d.resident(&["a", "ab/"], 10);
    assert_eq!(listed[0].len(), 2);
    assert!(listed[1].is_empty());
    // An empty prefix matches every file; none asked lists none.
    assert_eq!(d.resident(&[""], 10)[0].len(), 4);
    assert!(d.resident(&[], 10).is_empty());
}

thread_local! {
    static PREFIX_PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn record_prefix_probe() {
    PREFIX_PROBES.set(PREFIX_PROBES.get() + 1);
}

#[test]
fn listing_many_shards_prefixes_over_many_files_is_not_files_times_prefixes() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-many");
    let d = DiskTier::open(&tmp.path().join("t"), u64::MAX / 2, 4096, 1).unwrap();
    let shards = 8000;
    let prefixes: Vec<String> = (0..shards).map(|s| format!("base/logs/{s}/t=")).collect();
    for p in &prefixes {
        for f in 0..5 {
            d.put(&key(&format!("{p}1\0_0.f{f}\0123\0p")), 0, &[1; 8]);
        }
    }
    let asked: Vec<&str> = prefixes.iter().map(String::as_str).collect();
    PREFIX_PROBES.set(0);
    let listed = d.resident(&asked, 100);
    // Shard IDs have one to four digits. Each file needs at most one
    // lookup per distinct prefix length, regardless of runner speed.
    let probes = PREFIX_PROBES.get();
    assert!((1..=shards * 5 * 4).contains(&probes), "{probes} probes");
    assert_eq!(listed.len(), asked.len());
    for (pages, prefix) in listed.iter().zip(asked) {
        assert_eq!(pages.len(), 5);
        for (f, page) in pages.iter().enumerate() {
            assert_eq!(&*page.key, format!("{prefix}1\0_0.f{f}\0123\0p"));
        }
    }
}

/// How many of `hot` pages survive a one-pass scan through a full tier whose
/// eviction gives a page up to `chances` sweeps of the CLOCK hand.
fn hot_pages_left_after_a_scan(chances: u8) -> usize {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-scan");
    // Pages of one 4 KiB slot each, room for 16.
    let d = DiskTier::open(&tmp.path().join("t"), 16 * 4096, 4096, chances).unwrap();
    let hot = key("hot");
    let scan = key("scan");
    for p in 0..6 {
        d.put(&hot, p, &[1; 4096]);
        for _ in 0..4 {
            assert!(d.get(&hot, p).is_some());
        }
    }
    // Rounds of 8 scan pages, each read once; the hot pages are read every
    // other round, so the hand passes them more often than they are read.
    let mut next = 0;
    for round in 0..20 {
        if round % 2 == 0 {
            for p in 0..6 {
                for _ in 0..3 {
                    let _ = d.get(&hot, p);
                }
            }
        }
        for _ in 0..8 {
            d.put(&scan, next, &[2; 4096]);
            assert!(d.get(&scan, next).is_some());
            next += 1;
        }
    }
    (0..6).filter(|p| d.contains(&hot, *p)).count()
}

#[test]
fn pages_read_often_outlast_a_scan_when_eviction_counts_their_reads() {
    let one_bit = hot_pages_left_after_a_scan(1);
    let counted = hot_pages_left_after_a_scan(3);
    eprintln!("hot pages left of 6: chances 1 -> {one_bit}, chances 3 -> {counted}");
    assert!(
        counted > one_bit,
        "one-bit CLOCK kept {one_bit} of 6 hot pages, counted kept {counted}"
    );
}

#[test]
fn one_chance_is_the_plain_clock() {
    // The default keeps the old behaviour: a page read once is spared one
    // sweep, and the second finds it gone.
    let tmp = lucene_util::test_support::TempDir::new("page-disk-one");
    let d = DiskTier::open(&tmp.path().join("t"), 2 * 4096, 4096, 1).unwrap();
    let k = key("k");
    d.put(&k, 0, &[1; 10]);
    d.put(&k, 1, &[1; 10]);
    assert!(d.get(&k, 0).is_some());
    d.put(&k, 2, &[1; 10]);
    assert!(d.contains(&k, 0) && !d.contains(&k, 1) && d.contains(&k, 2));
}

/// How many new pages are put into a two-slot tier before page `a`, read
/// `reads` times, is evicted; the tier's chance ceiling is `chances`.
fn puts_before_eviction(reads: u32, chances: u8) -> u32 {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-ceiling");
    let d = DiskTier::open(&tmp.path().join("t"), 2 * 4096, 4096, chances).unwrap();
    let (a, n) = (key("a"), key("n"));
    d.put(&a, 0, &[1; 10]);
    for _ in 0..reads {
        assert!(d.get(&a, 0).is_some());
    }
    for i in 0..100 {
        d.put(&n, i, &[2; 10]);
        if !d.contains(&a, 0) {
            return i as u32;
        }
    }
    panic!("never evicted");
}

#[test]
fn a_page_survives_as_many_sweeps_as_its_reads_up_to_the_ceiling() {
    let by_ceiling: Vec<u32> = (1..=7).map(|c| puts_before_eviction(100, c)).collect();
    eprintln!("puts before eviction, ceilings 1..=7: {by_ceiling:?}");
    // A higher ceiling keeps a much-read page longer, each step more.
    assert!(by_ceiling.windows(2).all(|w| w[0] < w[1]), "{by_ceiling:?}");
    // Reads past the ceiling add nothing.
    for c in 1..=7u8 {
        assert_eq!(
            puts_before_eviction(100, c),
            puts_before_eviction(u32::from(c), c),
            "ceiling {c}"
        );
    }
    // Fewer reads than the ceiling buy fewer sweeps; none buy none.
    assert!(puts_before_eviction(2, 7) < puts_before_eviction(7, 7));
    assert!(puts_before_eviction(0, 7) < puts_before_eviction(1, 7));
    // Out-of-range ceilings are clamped to 1..=7.
    assert_eq!(puts_before_eviction(100, 0), puts_before_eviction(100, 1));
    assert_eq!(puts_before_eviction(100, 200), puts_before_eviction(100, 7));
}

#[test]
fn a_pinned_page_keeps_its_slot_whatever_its_chances_and_a_hand_with_nothing_to_take_stops() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-pinned-chances");
    let d = DiskTier::open(&tmp.path().join("t"), 2 * 4096, 4096, 7).unwrap();
    let (p, n) = (key("p"), key("n"));
    d.put(&p, 0, &[1; 10]);
    d.put(&p, 1, &[1; 10]);
    d.pin("p");
    for _ in 0..3 {
        assert!(d.get(&p, 0).is_some());
    }
    // Every slot is pinned: an unpinned page is refused and the pinned
    // pages and their chances are untouched.
    d.put(&n, 0, &[2; 10]);
    assert!(!d.contains(&n, 0));
    assert!(d.contains(&p, 0) && d.contains(&p, 1));
}

/// A read checks after it that its slot still holds the page it looked up:
/// however often the slot was reused meanwhile, it must not look unchanged.
#[test]
fn a_slot_reused_many_times_during_a_read_is_not_taken_for_the_same_page() {
    let tmp = lucene_util::test_support::TempDir::new("page-disk-reuse");
    let d = DiskTier::open(&tmp.path().join("t"), 4096, 4096, 1).unwrap();
    let a = key("a");
    d.put(&a, 0, &[0; 8]);
    let slot = DiskTier::slot_of(&lock_ignoring_poison(&d.state), &a, 0).unwrap();
    let generation = |d: &DiskTier| {
        lock_ignoring_poison(&d.state)
            .slot(slot)
            .unwrap()
            .generation
    };
    let looked_up = generation(&d);
    // Each reuse frees the slot and takes it again: twice 32,768 changes.
    for page in 1..=32_768u64 {
        d.put(&a, page, &page.to_le_bytes());
    }
    assert!(d.contains(&a, 32_768), "one slot, reused by every page");
    assert_ne!(generation(&d), looked_up);
}
