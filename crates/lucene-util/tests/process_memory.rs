//! A separate test binary isolates the process limit from parallel unit tests.
//! As in memory's unit tests, we report allocation changes by hand.

use lucene_util::memory::{
    checkpoint, enter, live_bytes, on_alloc, on_free, peak_bytes, process_limit, reserve,
    set_process_limit, stats, try_reserve, Reason, Scope, STEP,
};

#[test]
fn process_limit_distinguishes_optional_work_and_stops_only_affected_scopes() {
    let step = usize::try_from(STEP).unwrap();
    set_process_limit(STEP);
    assert_eq!(process_limit(), STEP);

    {
        let _guard = enter(Scope::new("reserve", 0, None));
        reserve(step).unwrap();
        assert!(!try_reserve(step + 1));
        checkpoint().unwrap();
        assert_eq!(stats().process_trips, 0);
        assert_eq!(reserve(step + 1).unwrap_err().reason, Reason::Process);
        assert_eq!(checkpoint().unwrap_err().reason, Reason::Process);
        assert_eq!(stats().process_trips, 1);
    }

    {
        let guard = enter(Scope::new("collect", 0, None));
        on_alloc(step);
        checkpoint().unwrap();
        assert_eq!(live_bytes(), STEP);
        // Entering the nested request must flush the parent's sub-step change.
        on_alloc(1);
        {
            let _nested = enter(Scope::new("idle", 0, None));
            assert_eq!(live_bytes(), STEP + 1);
            assert_eq!(guard.scope().used(), STEP + 1);
            checkpoint().unwrap();
        }
        let failure = checkpoint().unwrap_err();
        assert_eq!(failure.reason, Reason::Process);
        assert!(failure.message.contains("collect"));
        on_free(step + 1);
        assert_eq!(live_bytes(), 0);
        assert_eq!(peak_bytes(), STEP + 1);
        // Releasing memory lets new work start but cannot revive a stopped request.
        assert_eq!(checkpoint().unwrap_err().reason, Reason::Process);
        assert_eq!(stats().process_trips, 2);
    }

    let _guard = enter(Scope::new("next", 0, None));
    reserve(step).unwrap();
    set_process_limit(-1);
    assert_eq!(process_limit(), 0);
    reserve(step + 1).unwrap();
}
