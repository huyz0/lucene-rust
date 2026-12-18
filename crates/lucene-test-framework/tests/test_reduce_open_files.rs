//! `TestUtil.reduceOpenFiles` and `syncConcurrentMerges`: the live policy
//! and scheduler a writer shares are changed as Java changes them.

use lucene_index::merge_policy::api::{MergePolicy, NoMergePolicy, TieredMergePolicy};
use lucene_index::merge_policy::log::LogDocMergePolicy;
use lucene_index::merge_scheduler::ConcurrentMergeScheduler;
use lucene_test_framework::index::index_writer_config::{LiveMergePolicy, PolicyKind};
use lucene_test_framework::util::test_util::{reduce_open_files, sync_concurrent_merges};

fn no_cfs_ratio(p: &LiveMergePolicy) -> f64 {
    p.kind().policy().compound_file_settings().no_cfs_ratio
}

fn merge_factor(p: &LiveMergePolicy) -> Option<i32> {
    match &*p.kind() {
        PolicyKind::Log(lmp) => Some(lmp.merge_factor()),
        _ => None,
    }
}

#[test]
fn log_policy() {
    let mut lmp = (*LogDocMergePolicy::new()).clone();
    lmp.set_merge_factor(10).unwrap();
    lmp.compound_file_settings_mut()
        .set_no_cfs_ratio(0.1)
        .unwrap();
    let live = LiveMergePolicy::new(PolicyKind::Log(lmp));
    let cms = ConcurrentMergeScheduler::new();
    reduce_open_files(&live, Some(&cms));
    assert_eq!(no_cfs_ratio(&live), 1.0);
    assert_eq!(merge_factor(&live), Some(5));
    assert_eq!((cms.max_merge_count(), cms.max_thread_count()), (3, 2));
    sync_concurrent_merges(&cms).unwrap();

    // A factor already below 5 stays.
    live.change(|k| {
        let PolicyKind::Log(lmp) = k else {
            unreachable!()
        };
        lmp.set_merge_factor(3).unwrap();
    });
    reduce_open_files(&live, None);
    assert_eq!(merge_factor(&live), Some(3));
}

#[test]
fn tiered_limits_are_independently_capped_for_the_writers_live_policy() {
    for (at_once, per_tier, expected) in
        [(30, 4.0, (5, 4.0)), (3, 12.0, (3, 5.0)), (5, 5.0, (5, 5.0))]
    {
        let mut tmp = TieredMergePolicy::default();
        tmp.config.max_merge_at_once = at_once;
        tmp.config.segments_per_tier = per_tier;
        let writer = LiveMergePolicy::new(PolicyKind::Tiered(tmp));
        let shared = writer.clone();
        for _ in 0..2 {
            reduce_open_files(&shared, None);
            assert_eq!(no_cfs_ratio(&writer), 1.0);
            let PolicyKind::Tiered(policy) = &*writer.kind() else {
                panic!("tiered policy replaced");
            };
            assert_eq!(
                (
                    policy.config.max_merge_at_once,
                    policy.config.segments_per_tier
                ),
                expected
            );
        }
    }
}

#[test]
fn scheduler_limits_are_reset_even_without_a_merge_policy() {
    let live = LiveMergePolicy::new(PolicyKind::NoMerge(NoMergePolicy::default()));
    reduce_open_files(&live, None);
    assert_eq!(no_cfs_ratio(&live), 1.0);
    let cms = ConcurrentMergeScheduler::new();
    cms.set_max_merges_and_threads(1, 1).unwrap();
    reduce_open_files(&live, Some(&cms));
    assert_eq!(no_cfs_ratio(&live), 1.0);
    assert_eq!(merge_factor(&live), None);
    assert!(matches!(&*live.kind(), PolicyKind::NoMerge(_)));
    assert_eq!((cms.max_merge_count(), cms.max_thread_count()), (3, 2));
    sync_concurrent_merges(&cms).unwrap();
}
