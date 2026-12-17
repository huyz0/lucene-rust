#![cfg(test)]

use super::*;

#[test]
fn suffix_rules_leave_the_protected_region_untouched() {
    let mut env = SnowballEnv::default();
    let mut context = Context { i_x: 0, i_p1: 0 };
    // R1 starts after the first consonant following a vowel, here the s.
    assert!(env.set_current("husen"));
    assert!(r_mark_regions(&mut env, &mut context));
    assert_eq!(context.i_p1, 3);
    env.cursor = 2;
    assert!(!r_main_suffix(&mut env, &mut context));
    assert!(!r_consonant_pair(&mut env, &mut context));
    assert!(!r_other_suffix(&mut env, &mut context));
    assert_eq!((env.cursor, env.limit_backward), (2, 0));
    assert_eq!(String::from_utf16(env.current_units()).unwrap(), "husen");

    env.cursor = env.limit;
    assert!(r_main_suffix(&mut env, &mut context));
    assert_eq!(String::from_utf16(env.current_units()).unwrap(), "hus");
}
