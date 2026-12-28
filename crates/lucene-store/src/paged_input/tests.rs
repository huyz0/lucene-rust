#![cfg(test)]
// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use std::sync::atomic::AtomicUsize;

struct Pattern {
    len: usize,
    page: usize,
    fills: AtomicUsize,
    calls: AtomicUsize,
    fail_first: AtomicUsize,
    background: AtomicBool,
}

fn byte(i: usize) -> u8 {
    (i.wrapping_mul(2_654_435_761) >> 13) as u8
}

impl PageFiller for Pattern {
    fn fill(&self, pages: &[u64]) -> Result<Vec<Arc<[u8]>>> {
        if self.fail_first.load(Ordering::Relaxed) > 0 {
            self.fail_first.fetch_sub(1, Ordering::Relaxed);
            return Err(Error::Io(std::io::Error::other("transient")));
        }
        self.fills.fetch_add(pages.len(), Ordering::Relaxed);
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(pages
            .iter()
            .map(|&p| {
                let s = p as usize * self.page;
                let e = (s + self.page).min(self.len);
                (s..e).map(byte).collect::<Vec<u8>>().into()
            })
            .collect())
    }

    fn fill_background(&self, pages: Vec<u64>, sink: PageSink, done: BackgroundDone) -> bool {
        if !self.background.load(Ordering::Relaxed) {
            return false;
        }
        let me = Pattern {
            len: self.len,
            page: self.page,
            fills: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            fail_first: AtomicUsize::new(0),
            background: AtomicBool::new(false),
        };
        self.fills.fetch_add(pages.len(), Ordering::Relaxed);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2));
            done(me.fill_into(&pages, &sink));
        });
        true
    }
}

fn pattern(len: usize, page: usize) -> Arc<Pattern> {
    Arc::new(Pattern {
        len,
        page,
        fills: AtomicUsize::new(0),
        calls: AtomicUsize::new(0),
        fail_first: AtomicUsize::new(0),
        background: AtomicBool::new(false),
    })
}

#[test]
fn a_file_is_wholly_resident_once_every_page_is_read_within_budget() {
    let Some(pager) = Pager::spawn(false) else {
        return;
    };
    let page = 16 * 1024;
    let len = 8 * page;
    let input = pager.open(len, page, pattern(len, page), "whole").unwrap();
    assert!(!input.file.all_resident());
    let bytes = input.bytes();
    for i in 0..len / page {
        assert_eq!(bytes[i * page], byte(i * page));
    }
    // A handler marks a page live just after waking its reader.
    let waited = std::time::Instant::now();
    while !input.file.all_resident() {
        assert!(waited.elapsed() < Duration::from_secs(5), "never resident");
        std::thread::yield_now();
    }
    // Over budget, residency can change at any fault: not settled.
    pager.set_budget(4 * page as u64);
    assert!(!input.file.all_resident() || pager.resident_bytes() <= pager.budget());
}

#[test]
fn a_resident_page_with_a_hole_is_filled_again() {
    let Some(pager) = Pager::spawn(false) else {
        return;
    };
    let page = 16 * 1024;
    let len = 4 * page;
    let p = pattern(len, page);
    let os = pager.os_page;
    if os >= page {
        // No room for a hole inside one page.
        return;
    }
    let input = pager.open(len, page, p.clone(), "hole").unwrap();
    let bytes = input.bytes();
    assert_eq!(bytes[5], byte(5));
    // The handler marks the page after the copy that woke this thread.
    let waited = std::time::Instant::now();
    while !input.file.live[0].load(Ordering::Acquire) {
        assert!(
            waited.elapsed() < Duration::from_secs(5),
            "page 0 never marked"
        );
        std::thread::yield_now();
    }
    // What an eviction racing an install can leave: the page marked
    // resident with one of its OS pages gone.
    // SAFETY: drops one OS page inside the file's live mapping.
    unsafe {
        libc::madvise(
            bytes.as_ptr().add(os) as *mut libc::c_void,
            os,
            libc::MADV_DONTNEED,
        )
    };
    assert_eq!(bytes[os + 7], byte(os + 7));
    assert!(bytes.iter().enumerate().all(|(i, b)| *b == byte(i)));
}

#[test]
fn faults_and_will_need_fill_the_same_bytes_under_a_tiny_budget() {
    // A pager of its own: the budget below would starve other tests.
    let Some(pager) = Pager::spawn(false) else {
        eprintln!("userfaultfd unavailable; skipping");
        return;
    };
    let page = 16 * 1024;
    let lens = [0usize, 1, page - 1, page, page + 1, 300_000, 1 << 20];
    let files: Vec<_> = lens
        .iter()
        .map(|&len| {
            let p = pattern(len, page);
            let input = pager.open(len, page, p.clone(), "f").unwrap();
            (len, p, input)
        })
        .collect();
    pager.set_budget(64 * 1024);
    std::thread::scope(|s| {
        for t in 0..6usize {
            let files = &files;
            s.spawn(move || {
                for (len, _, input) in files {
                    let bytes = input.bytes();
                    assert_eq!(bytes.len(), *len);
                    if t % 2 == 0 {
                        input.will_need(0, *len).unwrap();
                    }
                    let step = 4096 * (1 + t % 5) + 17;
                    let mut i = (t * 977) % len.max(&1);
                    while i < *len {
                        assert_eq!(bytes[i], byte(i), "[{i}]");
                        i += step;
                    }
                    assert!(bytes.iter().enumerate().all(|(i, b)| *b == byte(i)));
                }
            });
        }
    });
    pager.set_budget(DEFAULT_BUDGET);
    assert!(files
        .iter()
        .any(|(_, p, _)| p.fills.load(Ordering::Relaxed) > 0));
    assert!(pager.faults() > 0 || files.iter().all(|(l, _, _)| *l == 0));
}

#[test]
fn sequential_faults_read_ahead_and_random_ones_do_not() {
    let Some(pager) = Pager::global() else {
        return;
    };
    let page = 16 * 1024;
    let len = 64 * page;
    let seq = pattern(len, page);
    let input = pager
        .open_with_readahead(len, page, seq.clone(), "seq", 8)
        .unwrap();
    let bytes = input.bytes();
    // A scan in order: windows of 1, 2, 4, 8, 8, ... pages.
    assert!(bytes.iter().enumerate().all(|(i, b)| *b == byte(i)));
    let calls = seq.calls.load(Ordering::Relaxed);
    assert!(calls <= 12, "{calls} fills for 64 pages read in order");
    assert_eq!(seq.fills.load(Ordering::Relaxed), 64);
    // Touches far apart never start a run: one page each.
    let rnd = pattern(len, page);
    let input = pager
        .open_with_readahead(len, page, rnd.clone(), "rnd", 8)
        .unwrap();
    let bytes = input.bytes();
    for p in [40usize, 3, 61, 17, 29] {
        assert_eq!(bytes[p * page + 5], byte(p * page + 5));
    }
    assert_eq!(rnd.fills.load(Ordering::Relaxed), 5);
}

#[test]
fn a_scan_backwards_reads_ahead_below_the_faulting_page() {
    let Some(pager) = Pager::global() else {
        return;
    };
    let page = 16 * 1024;
    let len = 64 * page;
    let seq = pattern(len, page);
    let input = pager
        .open_with_readahead(len, page, seq.clone(), "backwards", 8)
        .unwrap();
    let bytes = input.bytes();
    for p in (0..64).rev() {
        let at = p * page + 7;
        assert_eq!(bytes[at], byte(at));
    }
    let calls = seq.calls.load(Ordering::Relaxed);
    assert!(calls <= 14, "{calls} fills for 64 pages read backwards");
    assert_eq!(seq.fills.load(Ordering::Relaxed), 64);
}

#[test]
fn interleaved_scans_of_one_file_each_read_ahead() {
    let Some(pager) = Pager::global() else {
        return;
    };
    let page = 16 * 1024;
    let len = 256 * page;
    let seq = pattern(len, page);
    let input = pager
        .open_with_readahead(len, page, seq.clone(), "interleaved", 8)
        .unwrap();
    let bytes = input.bytes();
    // Four readers each scanning a quarter of the file in order, one page
    // at a time in turn: each keeps its own run.
    let quarter = len / 4;
    for step in 0..quarter / page {
        for q in 0..4 {
            let at = q * quarter + step * page;
            assert_eq!(bytes[at], byte(at));
        }
    }
    let calls = seq.calls.load(Ordering::Relaxed);
    assert!(calls <= 60, "{calls} fills for 256 pages in four runs");
    assert_eq!(seq.fills.load(Ordering::Relaxed), 256);
}

#[test]
fn a_scan_keeps_its_window_among_readers_at_random_places() {
    let Some(pager) = Pager::global() else {
        return;
    };
    let page = 16 * 1024;
    let len = 4096 * page;
    // A scan of the first 256 pages and, after every four of its pages, twelve reads at
    // places far apart in the rest of the file; the same random reads alone
    // on a second file say what they cost by themselves.
    let run = |label: &str, scan: bool| {
        let p = pattern(len, page);
        let input = pager
            .open_with_readahead(len, page, p.clone(), label, 8)
            .unwrap();
        let bytes = input.bytes();
        let mut x = 12_345usize;
        for burst in 0..64 {
            if scan {
                for page_no in burst * 4..burst * 4 + 4 {
                    assert_eq!(bytes[page_no * page], byte(page_no * page));
                }
            }
            for _ in 0..12 {
                x = x
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let q = 256 + (x >> 33) % 3840;
                assert_eq!(bytes[q * page + 9], byte(q * page + 9));
            }
        }
        p.calls.load(Ordering::Relaxed)
    };
    let alone = run("random-alone", false);
    let with_scan = run("scan-among-random", true);
    // The scan's own windows add a few dozen fills, not one per page.
    assert!(
        with_scan <= alone + 40,
        "{with_scan} fills with a 256-page scan, {alone} for the random reads alone"
    );
}

#[test]
fn background_read_ahead_reads_each_page_once() {
    let Some(pager) = Pager::global() else {
        return;
    };
    let page = 16 * 1024;
    let len = 64 * page;
    let seq = pattern(len, page);
    seq.background.store(true, Ordering::Relaxed);
    let input = pager
        .open_with_readahead(len, page, seq.clone(), "bg", 8)
        .unwrap();
    let bytes = input.bytes();
    assert!(bytes.iter().enumerate().all(|(i, b)| *b == byte(i)));
    assert_eq!(seq.fills.load(Ordering::Relaxed), 64);
}

#[test]
fn a_page_announced_again_survives_eviction() {
    let Some(pager) = Pager::spawn(false) else {
        return;
    };
    let page = 16 * 1024;
    let len = 16 * page;
    let p = pattern(len, page);
    let input = pager.open(len, page, p.clone(), "clock").unwrap();
    pager.set_budget(4 * page as u64);
    // Pages 0..4 resident, page 0 the oldest; announcing it again marks it.
    for i in 0..4 {
        input.will_need(i * page, 1).unwrap();
    }
    input.will_need(0, 1).unwrap();
    // Page 4 needs room: page 1, not the announced page 0, goes.
    input.will_need(4 * page, 1).unwrap();
    let before = p.fills.load(Ordering::Relaxed);
    input.will_need(0, 1).unwrap();
    assert_eq!(
        p.fills.load(Ordering::Relaxed),
        before,
        "page 0 was evicted"
    );
    input.will_need(page, 1).unwrap();
    assert_eq!(p.fills.load(Ordering::Relaxed), before + 1, "page 1 stayed");
    assert!(input.bytes().iter().enumerate().all(|(i, b)| *b == byte(i)));
}

#[test]
fn a_page_back_soon_after_eviction_survives_a_scan() {
    let Some(pager) = Pager::spawn(false) else {
        return;
    };
    let page = 16 * 1024;
    let len = 64 * page;
    let p = pattern(len, page);
    let input = pager.open(len, page, p.clone(), "scan").unwrap();
    pager.set_budget(8 * page as u64);
    let bytes = input.bytes();
    // Page 0 is read, pushed out by a scan, and read again: in use.
    assert_eq!(bytes[5], byte(5));
    for i in 1..12 {
        assert_eq!(bytes[i * page], byte(i * page));
    }
    // Eviction runs on the handler threads after each install.
    let waited = std::time::Instant::now();
    while input.file.live[0].load(Ordering::Acquire) || pager.resident_bytes() > pager.budget() {
        assert!(
            waited.elapsed() < Duration::from_secs(5),
            "page 0 never evicted"
        );
        std::thread::yield_now();
    }
    assert_eq!(bytes[5], byte(5));
    // A longer scan of pages read once does not push it out again.
    let before = p.fills.load(Ordering::Relaxed);
    for i in 12..64 {
        assert_eq!(bytes[i * page], byte(i * page));
    }
    let scanned = p.fills.load(Ordering::Relaxed);
    assert_eq!(bytes[5], byte(5));
    assert_eq!(
        p.fills.load(Ordering::Relaxed),
        scanned,
        "page 0 was evicted"
    );
    assert!(scanned - before >= 52);
}

#[test]
fn will_need_reports_a_fetch_error_and_a_fault_retries_it() {
    let Some(pager) = Pager::global() else {
        return;
    };
    let page = 16 * 1024;
    let p = pattern(100_000, page);
    let input = pager.open(100_000, page, p.clone(), "f").unwrap();
    p.fail_first.store(1, Ordering::Relaxed);
    assert!(input.will_need(0, 10).is_err());
    // The next fill fails once more; the fault handler retries it.
    p.fail_first.store(1, Ordering::Relaxed);
    assert_eq!(input.bytes()[50_000], byte(50_000));
    // Resident pages are not fetched again.
    input.will_need(0, 100).unwrap();
    let before = p.fills.load(Ordering::Relaxed);
    input.will_need(0, 100).unwrap();
    assert_eq!(p.fills.load(Ordering::Relaxed), before);
    assert!(input.will_need(200_000, 10).is_ok());
    assert!(input.will_need(5, 0).is_ok());
}

#[test]
fn a_page_that_cannot_be_read_fails_its_reads_then_recovers() {
    let Some(pager) = Pager::spawn(false) else {
        return;
    };
    let page = 16 * 1024;
    let p = pattern(100_000, page);
    let name = format!(
        "{}unreadable{}f.vec",
        std::path::MAIN_SEPARATOR,
        std::path::MAIN_SEPARATOR
    );
    let root = format!("{}unreadable", std::path::MAIN_SEPARATOR);
    let input = pager.open(100_000, page, p.clone(), &name).unwrap();
    let started = crate::read_failures::epoch();
    // Every attempt fails: a checked call is served zeros, not an abort.
    p.fail_first.store(usize::MAX, Ordering::Relaxed);
    crate::read_failures::set_checked(true);
    assert_eq!(input.bytes()[20_000], 0);
    crate::read_failures::set_checked(false);
    assert_eq!(pager.stats().read_errors, 1);
    let recorded = crate::read_failures::failure_under(&root, started).expect("recorded");
    assert!(recorded.contains("could not be read"), "{recorded}");
    // An announced read of the page fails directly.
    assert!(input.will_need(20_000, 1).is_err());
    // The disk recovers: once the zeros are dropped, the page reads.
    p.fail_first.store(0, Ordering::Relaxed);
    pager.drop_unreadable(Duration::ZERO);
    assert_eq!(input.bytes()[20_000], byte(20_000));
    input.will_need(0, 100_000).unwrap();
    // A call that started during the failure still sees it; a new one
    // does not.
    assert!(crate::read_failures::failure_under(&root, started).is_some());
    assert_eq!(
        crate::read_failures::failure_under(&root, crate::read_failures::epoch()),
        None
    );
}

#[test]
fn a_thread_outside_a_checked_call_waits_for_the_disk() {
    let Some(pager) = Pager::spawn(false) else {
        return;
    };
    let page = 16 * 1024;
    let p = pattern(100_000, page);
    let input = pager
        .open(100_000, page, p.clone(), "/waits/f.doc")
        .unwrap();
    p.fail_first.store(usize::MAX, Ordering::Relaxed);
    let healer = {
        let p = p.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(3000));
            p.fail_first.store(0, Ordering::Relaxed);
        })
    };
    // Past the retries the read keeps waiting, then gets the real bytes.
    assert_eq!(input.bytes()[40_000], byte(40_000));
    healer.join().unwrap();
    assert!(pager.stats().read_errors >= 1);
    assert_eq!(
        crate::read_failures::failure_under("/waits", 0),
        None,
        "nothing was served as zeros"
    );
}

#[test]
fn prefetch_by_address_fetches_each_file_s_ranges_in_one_batch() {
    let Some(pager) = Pager::global() else {
        return;
    };
    let page = 16 * 1024;
    let (a, b) = (pattern(200_000, page), pattern(200_000, page));
    let fa = pager.open(200_000, page, a.clone(), "a").unwrap();
    let fb = pager.open(200_000, page, b.clone(), "b").unwrap();
    let (x, y) = (fa.bytes(), fb.bytes());
    let heap = vec![1u8; 10];
    assert!(is_paged(x) && is_paged(&y[100..]));
    assert!(!is_paged(&heap) && !is_paged(&[]));
    prefetch(&[&x[..1], &x[100_000..150_000], &y[190_000..], &heap, &[]]).unwrap();
    // Pages 0 and 6..=9 of `a`, 11..=12 of `b`: one fill call each.
    assert_eq!(a.fills.load(Ordering::Relaxed), 5);
    assert_eq!(a.calls.load(Ordering::Relaxed), 1);
    assert_eq!(b.fills.load(Ordering::Relaxed), 2);
    assert_eq!(b.calls.load(Ordering::Relaxed), 1);
    assert_eq!(x[120_000], byte(120_000));
    assert_eq!(y[199_999], byte(199_999));
    // A fetch error comes back to the caller.
    b.fail_first.store(1, Ordering::Relaxed);
    assert!(prefetch(&[&y[50_000..50_001]]).is_err());
    assert_eq!(y[50_000], byte(50_000));
}

#[test]
fn pages_must_be_whole_os_pages() {
    let Some(pager) = Pager::global() else {
        return;
    };
    assert!(!pager.supports(100));
    assert!(pager.open(10, 100, pattern(10, 100), "f").is_err());
    assert!(pager.resident_bytes() <= DEFAULT_BUDGET);
}

#[test]
fn faults_are_served_on_the_faulting_thread_or_by_handler_threads() {
    for faults in [Faults::OnThread, Faults::Handlers] {
        let Some(pager) = Pager::spawn_serving(false, faults) else {
            return;
        };
        assert_eq!(pager.serves_on_thread(), faults == Faults::OnThread);
        let page = 16 * 1024;
        let len = 64 * page;
        let p = pattern(len, page);
        let input = pager.open(len, page, p.clone(), "modes").unwrap();
        // A budget below the file: threads fault, evict and refault.
        pager.set_budget(8 * page as u64);
        let bytes = input.bytes();
        std::thread::scope(|s| {
            for t in 0..4usize {
                s.spawn(move || {
                    for round in 0..3usize {
                        for i in (0..len).step_by(4096) {
                            let at = (i + t * 7919 + round * 104_729) % len;
                            assert_eq!(bytes[at], byte(at), "{faults:?} at {at}");
                        }
                    }
                });
            }
        });
        let stats = pager.stats();
        assert!(
            stats.faults > 0 && stats.evictions > 0,
            "{faults:?} {stats:?}"
        );
        assert!(stats.fault_nanos > 0, "{faults:?} {stats:?}");
        // A page that cannot be read is served as zeros to a checked
        // call, however its fault is served.
        pager.set_budget(DEFAULT_BUDGET);
        let q = pattern(100_000, page);
        let name = format!("/modes-{faults:?}/f.doc");
        let unreadable = pager.open(100_000, page, q.clone(), &name).unwrap();
        q.fail_first.store(usize::MAX, Ordering::Relaxed);
        crate::read_failures::set_checked(true);
        assert_eq!(unreadable.bytes()[20_000], 0);
        crate::read_failures::set_checked(false);
        assert!(crate::read_failures::failure_under(&format!("/modes-{faults:?}"), 0).is_some());
        q.fail_first.store(0, Ordering::Relaxed);
        pager.drop_unreadable(Duration::ZERO);
        assert_eq!(unreadable.bytes()[20_000], byte(20_000));
    }
}

#[test]
fn a_user_mode_only_pager_serves_user_reads() {
    let Some(pager) = Pager::spawn(true) else {
        return;
    };
    let page = 16 * 1024;
    let p = pattern(200_000, page);
    let input = pager.open(200_000, page, p, "f").unwrap();
    assert!(input.bytes().iter().enumerate().all(|(i, b)| *b == byte(i)));
}

#[test]
fn prefetched_holds_share_budget_and_survive_eviction() {
    let Some(pager) = Pager::spawn_serving(false, Faults::OnThread) else {
        assert!(
            std::env::var_os("LUCENE_REQUIRE_USERFAULTFD").is_none(),
            "on-thread pager unavailable"
        );
        return;
    };
    if !pager.serves_on_thread() {
        assert!(
            std::env::var_os("LUCENE_REQUIRE_USERFAULTFD").is_none(),
            "on-thread pager unavailable"
        );
        return;
    }
    let page = pager.os_page.max(16 * 1024);
    let len = 3 * page;
    let a = pattern(len, page);
    let b = pattern(len, page);
    let x = pager.open(len, page, a.clone(), "held").unwrap();
    let y = pager.open(len, page, b.clone(), "other").unwrap();
    pager.set_budget((len + page) as u64);
    let hold = residency::prefetch_pinned_on(pager, &[x.bytes(), &x.bytes()[1..]]).unwrap();
    let second = residency::prefetch_pinned_on(pager, &[&x.bytes()[..1], &y.bytes()[..0]]).unwrap();
    assert_eq!(b.calls.load(Ordering::Relaxed), 0);
    assert_eq!(a.fills.load(Ordering::Relaxed), 3);
    assert!(matches!(
        pager.open(2 * page, 2 * page, pattern(2 * page, 2 * page), "larger page"),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock
    ));
    let refused = residency::prefetch_pinned_on(pager, &[y.bytes()]);
    assert!(matches!(refused, Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock));
    assert_eq!(b.calls.load(Ordering::Relaxed), 0);
    // An unrelated synchronous fault makes progress with the held pages
    // occupying all but one page of the budget.
    assert_eq!(y.bytes()[100], byte(100));
    // Even an independent prefetch that tries to fill the cache cannot drop
    // any of the three held pages.
    prefetch_on(pager, &[y.bytes()]).unwrap();
    assert!(pager.stats().evictions > 0);
    assert!(x.file.all_resident());
    drop(hold);
    assert!(matches!(
        residency::prefetch_pinned_on(pager, &[y.bytes()]),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock
    ));
    drop(second);
    let hold = residency::prefetch_pinned_on(pager, &[y.bytes()]).unwrap();
    assert!(y.file.all_resident());
    assert!(!x.file.all_resident());
    drop(hold);
}

#[test]
fn a_failed_pinned_prefetch_releases_its_admission() {
    let Some(pager) = Pager::spawn(false) else {
        assert!(
            std::env::var_os("LUCENE_REQUIRE_USERFAULTFD").is_none(),
            "pager unavailable"
        );
        return;
    };
    let page = pager.os_page.max(16 * 1024);
    let broken = pattern(page, page);
    broken.fail_first.store(1, Ordering::Relaxed);
    let a = pager.open(page, page, broken, "broken").unwrap();
    let b = pager.open(page, page, pattern(page, page), "new").unwrap();
    pager.set_budget((2 * page) as u64);
    assert!(residency::prefetch_pinned_on(pager, &[a.bytes()]).is_err());
    let hold = residency::prefetch_pinned_on(pager, &[b.bytes()]).unwrap();
    assert!(b.file.all_resident());
    drop(hold);
}

#[test]
fn a_pinned_prefetch_refuses_pending_pages_and_repairs_stale_residency() {
    let Some(pager) = Pager::spawn(false) else {
        assert!(
            std::env::var_os("LUCENE_REQUIRE_USERFAULTFD").is_none(),
            "pager unavailable"
        );
        return;
    };
    let page = pager.os_page.max(16 * 1024);
    let data = pager
        .open(page, page, pattern(page, page), "pending")
        .unwrap();
    pager.set_budget((2 * page) as u64);
    data.file.inflight[0].store(true, Ordering::Release);
    assert!(matches!(
        residency::prefetch_pinned_on(pager, &[data.bytes()]),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock
    ));
    data.file.inflight[0].store(false, Ordering::Release);
    let hold = residency::prefetch_pinned_on(pager, &[data.bytes()]).unwrap();
    drop(hold);
    // A pending failure can leave a physically resident placeholder.
    data.file.unreadable[0].store(true, Ordering::Release);
    assert!(matches!(
        residency::prefetch_pinned_on(pager, &[data.bytes()]),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock
    ));
    data.file.unreadable[0].store(false, Ordering::Release);

    // Model an install that set the logical bit before an older eviction
    // dropped the page. Ordinary prefetch trusts the stale logical bit.
    // SAFETY: the input keeps the entire mapping live and owns its pages.
    let rc = unsafe {
        libc::madvise(
            data.file.base as *mut libc::c_void,
            page,
            libc::MADV_DONTNEED,
        )
    };
    assert_eq!(rc, 0);
    assert!(data.file.live[0].load(Ordering::Acquire));
    let charged = pager.resident_bytes();
    let hold = residency::prefetch_pinned_on(pager, &[&data.bytes()[1..]]).unwrap();
    assert!(crate::directory::pages_resident(data.bytes()));
    assert_eq!(pager.resident_bytes(), charged);
    assert_eq!(data.bytes()[100], byte(100));
    drop(hold);
}

#[test]
fn simultaneous_evictions_keep_the_unheld_fault_page() {
    let Some(pager) = Pager::spawn(false) else {
        assert!(
            std::env::var_os("LUCENE_REQUIRE_USERFAULTFD").is_none(),
            "pager unavailable"
        );
        return;
    };
    let page = pager.os_page.max(16 * 1024);
    let held = pager.open(page, page, pattern(page, page), "held").unwrap();
    let other = pager
        .open(2 * page, page, pattern(2 * page, page), "other")
        .unwrap();
    pager.set_budget((3 * page) as u64);
    let hold = residency::prefetch_pinned_on(pager, &[held.bytes()]).unwrap();
    prefetch_on(pager, &[other.bytes()]).unwrap();
    assert_eq!(pager.resident_bytes(), (3 * page) as u64);
    // Publish the lower limit without evicting yet. Interleave another
    // eviction after selection and before the first physical drop.
    pager.budget.store((2 * page) as u64, Ordering::Relaxed);
    assert!(pager.evict_batch_with(|drops| {
        assert_eq!(drops.len(), 1);
        std::thread::scope(|scope| {
            assert!(!scope.spawn(|| pager.evict_batch()).join().unwrap());
        });
        pager.drop_pages(drops);
    }));
    assert_eq!(pager.resident_bytes(), (2 * page) as u64);
    assert_eq!(other.file.live_count.load(Ordering::Acquire), 1);
    assert!(held.file.all_resident());
    drop(hold);
}

// Simulate host reads even on machines without a fault descriptor. The slices
// belong to these tests. No file owns a mapping (map_len stays zero), no filler
// can install a page, and only evict_batch_with selects victims over budget.
fn admission_pager() -> Pager {
    Pager {
        uffd: std::fs::File::open("/dev/null").unwrap().into(),
        thread_ids: false,
        on_thread: false,
        os_page: 4096,
        files: Default::default(),
        resident: Default::default(),
        holds: Default::default(),
        page_sizes: Default::default(),
        evicted_units: Default::default(),
        resident_bytes: Default::default(),
        budget: AtomicU64::new(8 * 4096),
        faults: Default::default(),
        refaults: Default::default(),
        fault_nanos: Default::default(),
        evictions: Default::default(),
        read_errors: Default::default(),
        unreadable: Default::default(),
        sweeper: std::sync::Once::new(),
        batch_drop: Mutex::new(None),
    }
}

struct RefusedRead {
    background: bool,
    requested: Mutex<Vec<Vec<u64>>>,
}

impl PageFiller for RefusedRead {
    fn fill(&self, pages: &[u64]) -> Result<Vec<Arc<[u8]>>> {
        self.requested.lock().unwrap().push(pages.to_vec());
        Err(Error::Io(std::io::Error::other("temporarily unavailable")))
    }

    fn fill_background(&self, pages: Vec<u64>, _: PageSink, done: BackgroundDone) -> bool {
        if !self.background {
            return false;
        }
        self.requested.lock().unwrap().push(pages);
        done(Err(undecodable(&Error::Corrupted(
            "authentication failed".into(),
        ))));
        true
    }
}

fn registered_pages(
    pager: &'static Pager,
    bytes: &[u8],
    background: bool,
) -> (Arc<File>, Arc<RefusedRead>) {
    let filler = Arc::new(RefusedRead {
        background,
        requested: Default::default(),
    });
    let mut input = pager
        .open(0, 4096, filler.clone(), "private-read-test")
        .unwrap();
    let file = Arc::get_mut(&mut input.file).unwrap();
    file.base = bytes.as_ptr() as usize;
    file.len = bytes.len();
    file.pages = bytes.len().div_ceil(file.page);
    for _ in 0..file.pages {
        file.live.push(AtomicBool::new(false));
        file.inflight.push(AtomicBool::new(false));
        file.unreadable.push(AtomicBool::new(false));
        file.referenced.push(AtomicBool::new(false));
        file.evicted_at.push(AtomicU32::new(0));
    }
    let base = file.base;
    pager.track_page_size(4096).unwrap();
    pager
        .files
        .write()
        .unwrap()
        .insert(base, Arc::downgrade(&input.file));
    (Arc::clone(&input.file), filler)
}

#[test]
fn overlapping_readers_keep_one_reservation_until_the_last_release() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let a = vec![7u8; 8192];
    let b = vec![9u8; 8192];
    let (one, first) = registered_pages(pager, &a, false);
    let (two, second) = registered_pages(pager, &b, false);
    for file in [&one, &two] {
        for i in 0..2 {
            file.live[i].store(true, Ordering::Release);
            pager.admit(file, i);
        }
    }
    prefetch_on(pager, &[&a, &b, &a[1..]]).unwrap();
    let hold = residency::prefetch_pinned_on(pager, &[&a, &a[1..], &[]]).unwrap();
    let shared = residency::prefetch_pinned_on(pager, &[&a[4096..]]).unwrap();
    assert_eq!(
        pager.holds.read().unwrap().required_resident_bytes(4096),
        12288
    );
    drop(hold);
    assert!(pager.holds.read().unwrap().contains(one.base));
    pager.set_budget(12288);
    assert!(pager.track_page_size(8192).is_err());
    assert!(residency::prefetch_pinned_on(pager, &[&b]).is_err());
    assert!(two.missing(&[(0, 1)]).is_empty());
    assert!(pager.evict_batch_with(|victims| {
        assert_eq!(victims.len(), 1);
        assert_eq!(victims[0].1, two.base + 4096);
    }));
    assert_eq!(pager.resident_bytes(), 12288);
    assert!(one.all_resident());
    drop(shared);
    assert!(!pager.holds.read().unwrap().contains(one.base));
    pager.track_page_size(8192).unwrap();
    assert_eq!(pager.largest_page(), 8192);
    pager.untrack_page_size(8192);
    assert_eq!(pager.largest_page(), 4096);
    two.live[1].store(true, Ordering::Release);
    pager.admit(&two, 1);
    assert_eq!(pager.stats().refaults, 1);
    pager.set_budget(0);
    // Two pages stay whatever the budget.
    assert!(pager.evict_batch_with(|victims| assert_eq!(victims.len(), 2)));
    assert_eq!(pager.resident_bytes(), 8192);
    assert_eq!(pager.stats().evictions, 3);
    assert!(first.requested.lock().unwrap().is_empty());
    assert!(second.requested.lock().unwrap().is_empty());
}

#[test]
fn a_failed_parallel_prefetch_releases_all_holds_and_retains_decode_failure() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let a = vec![1u8; 8192];
    let b = vec![2u8; 8192];
    let (one, first) = registered_pages(pager, &a, false);
    let (two, second) = registered_pages(pager, &b, true);
    let ranges = [&a[4096..], &a[4097..], &b[..], &a[..12]];
    assert!(residency::prefetch_pinned_on(pager, &ranges).is_err());
    assert_eq!(pager.holds.read().unwrap().required_resident_bytes(4096), 0);
    assert_eq!(*first.requested.lock().unwrap(), [vec![0, 1]]);
    assert_eq!(*second.requested.lock().unwrap(), [vec![0, 1]]);
    assert!(one.check().is_ok());
    assert!(matches!(two.check(), Err(Error::Corrupted(m)) if m == "authentication failed"));
    assert!(prefetch_on(pager, &[&b]).is_err());
    assert_eq!(second.requested.lock().unwrap().len(), 1);
    crate::read_failures::forget(two.owner());
    one.unreadable[0].store(true, Ordering::Release);
    one.unreadable_count.store(1, Ordering::Release);
    assert!(one.check_readable(&[1]).is_ok());
    assert!(prefetch_on(pager, &[&a[..8]]).is_err());
    assert_eq!(first.requested.lock().unwrap().len(), 1);
    one.inflight[1].store(true, Ordering::Release);
    assert!(one.missing(&[(4096, usize::MAX), (8192, 1)]).is_empty());
    assert!(one.fill(&[]).is_ok());
}

#[test]
fn read_ahead_hints_do_not_hide_missing_pages_after_a_failed_fetch() {
    // The public address-based API consults a process-wide OnceLock. Give
    // this test a private process so other tests still see the real pager.
    const CHILD: &str = "LUCENE_STORE_TEST_READ_AHEAD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("paged_input::tests::read_ahead_hints_do_not_hide_missing_pages_after_a_failed_fetch")
            .arg("--nocapture")
            .env(CHILD, "1")
            .env("PAGE_CACHE_FAULT_HANDLING", "ThReAdS")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("read-ahead checked"),
            "{output:?}"
        );
        return;
    }
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    assert_eq!(Faults::from_env(), Faults::Handlers);
    assert!(GLOBAL.set(Some(pager)).is_ok());
    let bytes = vec![7; 8192];
    let (file, filler) = registered_pages(pager, &bytes, false);
    // An empty request and an ordinary buffer never consume admission.
    let plain = residency::prefetch_pinned(&[b"ordinary bytes", &[]]).unwrap();
    assert_eq!(pager.holds.read().unwrap().required_resident_bytes(4096), 0);
    drop(plain);
    assert!(crate::is_resident(b"ordinary bytes"));
    assert!(!crate::is_resident(&bytes));
    assert!(crate::is_prefetchable(&bytes));
    crate::read_ahead(&bytes[..0]);
    assert!(filler.requested.lock().unwrap().is_empty());

    file.live[0].store(true, Ordering::Release);
    assert!(crate::is_resident(&bytes[..4096]));
    assert!(!crate::is_resident(&bytes[..4097]));
    crate::read_ahead(&bytes);
    assert_eq!(*filler.requested.lock().unwrap(), vec![vec![1]]);
    assert!(!crate::is_resident(&bytes));
    assert!(crate::prefetch(&[&bytes]).is_err());
    assert_eq!(*filler.requested.lock().unwrap(), vec![vec![1], vec![1]]);
    assert!(residency::prefetch_pinned(&[&bytes]).is_err());
    assert_eq!(pager.holds.read().unwrap().required_resident_bytes(4096), 0);
    file.live[1].store(true, Ordering::Release);
    let hold = residency::prefetch_pinned(&[&bytes[..8], &bytes[8190..]]).unwrap();
    assert_eq!(
        pager.holds.read().unwrap().required_resident_bytes(4096),
        12288
    );
    drop(hold);
    assert_eq!(pager.holds.read().unwrap().required_resident_bytes(4096), 0);
    // A failed worker holding the registry lock must not make the
    // remaining registrations invisible or turn failed reads into hits.
    assert!(std::thread::spawn(move || {
        let _guard = pager.files.write().unwrap();
        panic!("registration interrupted");
    })
    .join()
    .is_err());
    file.live[1].store(false, Ordering::Release);
    assert!(is_paged(&bytes));
    assert!(may_fetch(&bytes));
    assert!(!is_resident(&bytes));
    assert!(prefetch(&[&bytes]).is_err());
    assert!(!pager.resolve(file.base + file.len, None));
    assert!(is_resident(&bytes[bytes.len()..]));
    println!("read-ahead checked");
}

#[test]
fn a_short_batch_never_publishes_misaligned_pages() {
    struct Short;
    impl PageFiller for Short {
        fn fill(&self, _: &[u64]) -> Result<Vec<Arc<[u8]>>> {
            Ok(vec![Arc::from([1u8; 32])])
        }
    }
    let sink: PageSink = Arc::new(|_, _| panic!("partial page published"));
    let error = Short.fill_into(&[0, 2], &sink).unwrap_err();
    assert_eq!(error.to_string(), "1 of 2 pages returned");
    assert_eq!(undecodable(&error).to_string(), error.to_string());
    // Retrying just the missing page should publish the supplied index,
    // even when it is not the first page in the file.
    let delivered = Arc::new(Mutex::new(Vec::new()));
    let calls = delivered.clone();
    let retry: PageSink = Arc::new(move |page, bytes| {
        calls.lock().unwrap().push((page, bytes.to_vec()));
    });
    Short.fill_into(&[2], &retry).unwrap();
    assert_eq!(*delivered.lock().unwrap(), [(2, vec![1; 32])]);
}

#[test]
fn prefetch_surfaces_abandoned_callbacks_and_worker_failures() {
    enum BrokenWorker {
        Lost,
        Failed,
        Panicked,
    }
    impl PageFiller for BrokenWorker {
        fn fill(&self, _: &[u64]) -> Result<Vec<Arc<[u8]>>> {
            panic!("worker stopped before delivering a page")
        }
        fn fill_background(&self, _: Vec<u64>, _: PageSink, done: BackgroundDone) -> bool {
            match self {
                Self::Lost => true,
                Self::Failed => {
                    done(Err(Error::Io(std::io::Error::other("read interrupted"))));
                    true
                }
                Self::Panicked => false,
            }
        }
    }
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    for (failure, expected) in [
        (BrokenWorker::Lost, "a page read did not complete"),
        (BrokenWorker::Failed, "read interrupted"),
        (BrokenWorker::Panicked, "a prefetch thread panicked"),
    ] {
        // No worker can supply bytes. The zero-length handle exercises
        // completion and error handling without a kernel fault handler.
        let input = pager
            .open(0, 4096, Arc::new(failure), "interrupted")
            .unwrap();
        let work = [(input.file.clone(), vec![0])];
        let err = prefetch_files(&work).unwrap_err();
        assert_eq!(err.to_string(), expected);
        assert!(
            input.file.check().is_ok(),
            "a transient failure must permit retry"
        );
    }
}

#[test]
fn prefetch_retains_the_first_error_when_other_files_are_already_unreadable() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let a = vec![0u8; 4096];
    let b = vec![0u8; 4096];
    let (one, first) = registered_pages(pager, &a, false);
    let (two, second) = registered_pages(pager, &b, false);
    let _ = one.fail("bad header");
    two.unreadable[0].store(true, Ordering::Release);
    two.unreadable_count.store(1, Ordering::Release);
    let mut work = [(one.clone(), Vec::new()), (two, vec![0])];
    assert!(
        matches!(prefetch_files(&work),Err(Error::Corrupted(message)) if message=="bad header")
    );
    work.reverse();
    assert!(prefetch_files(&work)
        .unwrap_err()
        .to_string()
        .contains("page 0"));
    assert!(first.requested.lock().unwrap().is_empty());
    assert!(second.requested.lock().unwrap().is_empty());
    crate::read_failures::forget(one.owner());
}

#[test]
fn a_declined_background_read_returns_only_unclaimed_pages() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let bytes = vec![0u8; 3 * 4096];
    let (file, reader) = registered_pages(pager, &bytes, false);
    file.inflight[1].store(true, Ordering::Release);
    assert_eq!(file.start_background(&[0, 1, 2]), [0, 2]);
    assert_eq!(file.missing(&[(0, bytes.len())]), [0, 2]);
    file.finish_background(&[1]);
    assert_eq!(file.missing(&[(0, bytes.len())]), [0, 1, 2]);
    assert!(reader.requested.lock().unwrap().is_empty());
    // The weak registration no longer denotes an open file.
    drop(file);
    prefetch_on(pager, &[&bytes]).unwrap();
    assert!(reader.requested.lock().unwrap().is_empty());
}

#[test]
fn a_failed_kernel_registration_does_not_consume_page_budget() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    // The admission fixture's descriptor is /dev/null. It cannot register
    // a live mapping, even when the requested page size is valid.
    let pager = PAGER.get_or_init(admission_pager);
    let page = pager.os_page;
    let filler = pattern(page, page);
    assert!(matches!(
        pager.open(page, page, filler.clone(), "registration"),
        Err(Error::Io(_))
    ));
    assert!(pager.files.read().unwrap().is_empty());
    assert_eq!(pager.resident_bytes(), 0);
    assert_eq!(filler.calls.load(Ordering::Relaxed), 0);
    assert!(pager
        .open(0, page, filler, "empty")
        .unwrap()
        .bytes()
        .is_empty());
}

#[test]
fn expiring_an_unreadable_page_invalidates_a_racing_admission() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let data = vec![0u8; 4096];
    let (file, _) = registered_pages(pager, &data, false);
    // A completed read raced with a failed page's replacement. A later
    // retry must fetch it again and must not charge the same page twice.
    file.unreadable[0].store(true, Ordering::Release);
    file.unreadable_count.store(1, Ordering::Release);
    pager
        .unreadable
        .lock()
        .unwrap()
        .push((Arc::downgrade(&file), 0, std::time::Instant::now()));
    file.live[0].store(true, Ordering::Release);
    pager.admit(&file, 0);
    assert_eq!(pager.resident_bytes(), 4096);
    assert!(file.check_readable(&[0]).is_err());
    pager.drop_unreadable(Duration::ZERO);
    assert_eq!(pager.resident_bytes(), 0);
    assert!(!file.all_resident());
    assert_eq!(file.missing(&[(0, 4096)]), [0]);
    assert!(file.check_readable(&[0]).is_ok());
    pager.drop_unreadable(Duration::ZERO);
    assert_eq!(pager.resident_bytes(), 0);
}

#[test]
fn per_range_eviction_preserves_the_page_between_two_victims() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    // Use a private anonymous mapping so MADV_DONTNEED gives zero-filled
    // pages back. A 64 KiB stride also accommodates larger OS pages.
    let stride = 64 * 1024;
    let mut mapping = memmap2::MmapMut::map_anon(3 * stride).unwrap();
    mapping.fill(0x5a);
    let (file, _) = registered_pages(pager, &mapping, false);
    let base = file.base;
    pager.drop_pages(&[]);
    assert!(mapping.iter().all(|&byte| byte == 0x5a));

    // With no batch descriptor the pager must release each range separately.
    pager.drop_pages(&[
        (file.clone(), base, stride),
        (file, base + 2 * stride, stride),
    ]);
    assert!(mapping[..stride].iter().all(|&byte| byte == 0));
    assert!(mapping[stride..2 * stride].iter().all(|&byte| byte == 0x5a));
    assert!(mapping[2 * stride..].iter().all(|&byte| byte == 0));
}

#[test]
fn lowering_the_budget_defers_eviction_until_the_hold_expires() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let mut bytes = memmap2::MmapMut::map_anon(8192).unwrap();
    bytes.fill(7);
    let (file, reader) = registered_pages(pager, &bytes, false);
    for i in 0..2 {
        file.live[i].store(true, Ordering::Release);
        pager.admit(&file, i);
    }
    let hold = residency::prefetch_pinned_on(pager, &[&bytes]).unwrap();
    assert!(file.all_resident());
    pager.set_budget(0);
    assert!(!pager.evict_batch());
    assert_eq!(pager.resident_bytes(), 8192);
    // The fast path also requires the pager to be within budget. Both
    // pages are still live while pinned, even though that check fails.
    assert!(!file.all_resident());
    assert!(file.missing(&[(0, bytes.len())]).is_empty());
    drop(hold);
    // Two pages stay whatever the budget.
    assert_eq!(pager.stats().evictions, 0);
    assert_eq!(pager.resident_bytes(), 8192);
    assert!(reader.requested.lock().unwrap().is_empty());
}

#[test]
fn prefetch_ignores_ranges_outside_the_registered_slice() {
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let bytes = vec![0u8; 3 * 4096];
    prefetch_on(pager, &[&bytes]).unwrap();
    let (file, reader) = registered_pages(pager, &bytes[4096..8192], false);
    prefetch_on(pager, &[&bytes[..4096], &bytes[8192..]]).unwrap();
    assert!(reader.requested.lock().unwrap().is_empty());
    assert_eq!(file.missing(&[(0, 4096)]), [0]);
}

/// A budget below one page: the page a read faults in stays until the read
/// has it.
#[test]
fn a_budget_below_a_page_still_serves_reads() {
    let Some(pager) = Pager::spawn(false) else {
        return;
    };
    let page = pager.os_page.max(16 * 1024);
    let len = 4 * page;
    let input = pager.open(len, page, pattern(len, page), "tiny").unwrap();
    pager.set_budget(1);
    for i in [2, 0, 3, 1] {
        let at = i * page + 100;
        assert_eq!(input.bytes()[at], byte(at));
    }
}

/// Files opened, read and closed leave no queue entries behind, eviction
/// never having run.
#[test]
fn closed_files_leave_the_eviction_queues() {
    let entry = |file: &Arc<File>| (Arc::downgrade(file), 0, 4096);
    static PAGER: OnceLock<Pager> = OnceLock::new();
    let pager = PAGER.get_or_init(admission_pager);
    let bytes = vec![1u8; 4096];
    let (open, _reader) = registered_pages(pager, &bytes, false);
    let mut q = Queues::default();
    q.probation.push_back(entry(&open));
    q.protect(entry(&open));
    for i in 0..10 * MIN_SWEEP {
        let gone = (Weak::new(), 0, 4096);
        q.sweep_closed();
        if i % 2 == 0 {
            q.probation.push_back(gone);
        } else {
            q.protect(gone);
        }
        assert!(q.probation.len() + q.protected.len() <= MIN_SWEEP);
    }
    q.sweep_at = 0;
    while q.probation.len() + q.protected.len() < MIN_SWEEP {
        q.probation.push_back((Weak::new(), 0, 4096));
    }
    q.sweep_closed();
    assert_eq!((q.probation.len(), q.protected.len()), (1, 1));
    assert_eq!(q.protected_bytes, 4096);
}
