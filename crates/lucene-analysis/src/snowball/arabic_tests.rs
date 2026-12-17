#![cfg(test)]

use super::*;

// The verb rules run first and accept the same possessive endings. Exercise
// the noun rule independently so a change to its length guards is visible.
#[test]
fn possessive_endings_require_three_remaining_letters() {
    let mut env = SnowballEnv::default();
    let mut context = Context {
        b_is_defined: false,
        b_is_verb: false,
        b_is_noun: true,
    };
    for ending in ["ك", "ه", "ي", "نا", "ها", "كم", "هم", "هن", "كما", "هما"] {
        for (base, strip) in [("يد", false), ("بيت", true)] {
            let word = format!("{base}{ending}");
            assert!(env.set_current(&word));
            env.cursor = env.limit;
            assert_eq!(
                r_Suffix_Noun_Step1a(&mut env, &mut context),
                strip,
                "{word}"
            );
            let expected = if strip { base } else { &word };
            assert_eq!(String::from_utf16(env.current_units()).unwrap(), expected);
        }
    }
}
