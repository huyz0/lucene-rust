//! Which keys a segment may hold, small enough to stay in RAM: a commit to a
//! key looks for its version in every segment, and most have none.
//!
//! A split-block Bloom filter: a key sets one bit in each of the eight words
//! of one 32-byte block, so a look reads one cache line. At ten bits a key
//! about one in a hundred of the keys a segment lacks passes.

use lucene_util::string_helper::murmurhash3_x64_128;

const BITS_PER_KEY: usize = 10;
const WORDS: usize = 8;
const BLOCK_BITS: usize = WORDS * 32;
/// Odd, so each word takes other bits of the hash (those Parquet's filter
/// uses).
const SALT: [u32; WORDS] = [
    0x47b6_137b,
    0x4497_4d91,
    0x8824_ad5b,
    0xa2b7_289d,
    0x7054_95c7,
    0x2df1_424b,
    0x9efc_4947,
    0x5c6b_fb31,
];

/// The keys from `from` on, up to and without `to`; without it, all after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRange {
    pub from: Vec<u8>,
    pub to: Option<Vec<u8>>,
}

impl KeyRange {
    /// Whether `key` is in it.
    pub fn contains(&self, key: &[u8]) -> bool {
        self.from.as_slice() <= key && self.to.as_deref().is_none_or(|to| key < to)
    }

    /// Whether every key in `other`, all keys without one, is in it.
    pub(crate) fn covers(&self, other: Option<&KeyRange>) -> bool {
        let ends_later = |other: &KeyRange| match (&self.to, &other.to) {
            (Some(to), Some(others)) => others <= to,
            (Some(_), None) => false,
            (None, _) => true,
        };
        other.map_or(self.from.is_empty() && self.to.is_none(), |other| {
            self.from <= other.from && ends_later(other)
        })
    }
}

/// See the module documentation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    pub(crate) blocks: Vec<[u32; WORDS]>,
    /// The least and the greatest key; `None` without any.
    pub(crate) bounds: Option<(Vec<u8>, Vec<u8>)>,
}

impl Keys {
    /// Room for `n` keys.
    pub(crate) fn new(n: usize) -> Self {
        let blocks = n.saturating_mul(BITS_PER_KEY).div_ceil(BLOCK_BITS);
        Keys {
            blocks: vec![[0; WORDS]; blocks],
            bounds: None,
        }
    }

    pub(crate) fn add(&mut self, key: &[u8]) {
        let (at, bits) = place(key, self.blocks.len());
        for (word, bit) in self.blocks.iter_mut().skip(at).take(1).flatten().zip(bits) {
            *word |= bit;
        }
        match &mut self.bounds {
            None => self.bounds = Some((key.to_vec(), key.to_vec())),
            Some((least, _)) if key < least.as_slice() => *least = key.to_vec(),
            Some((_, greatest)) if key > greatest.as_slice() => *greatest = key.to_vec(),
            Some(_) => {}
        }
    }

    /// `false` for a key that was not added; for one in a hundred of them,
    /// and every one that was, `true`.
    pub(crate) fn may_hold(&self, key: &[u8]) -> bool {
        let (at, bits) = place(key, self.blocks.len());
        let block = self.blocks.get(at);
        block.is_some_and(|b| b.iter().zip(bits).all(|(word, bit)| word & bit != 0))
    }

    /// Whether every key is in `range`.
    pub(crate) fn all_in(&self, range: &KeyRange) -> bool {
        let bounds = self.bounds.as_ref();
        bounds.is_none_or(|(least, greatest)| range.contains(least) && range.contains(greatest))
    }
}

/// The block of `key` among `blocks`, and its bit in each word.
fn place(key: &[u8], blocks: usize) -> (usize, [u32; WORDS]) {
    let [block, bits] = murmurhash3_x64_128(key, 0).map(i64::cast_unsigned);
    // The high half of the product: even over `blocks` without a division.
    let blocks = u128::try_from(blocks).unwrap_or(0);
    let at = u128::from(block).saturating_mul(blocks) >> 64;
    let bits = u32::try_from(bits >> 32).unwrap_or(0);
    (
        usize::try_from(at).unwrap_or(usize::MAX),
        SALT.map(|salt| 1 << (bits.wrapping_mul(salt) >> 27)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_what_was_added_and_little_else() {
        for n in [1u32, 20, 26, 1_000, 100_000] {
            let mut keys = Keys::new(n as usize);
            (0..n).for_each(|i| keys.add(format!("row{i}").as_bytes()));
            assert!((0..n).all(|i| keys.may_hold(format!("row{i}").as_bytes())));
            let wrong = (n..n + 100_000)
                .filter(|i| keys.may_hold(format!("row{i}").as_bytes()))
                .count();
            assert!(wrong < 2_000, "{wrong} of 100,000 with {n} keys");
        }
        assert!(!Keys::new(0).may_hold(b"a"));
        assert!(!Keys::default().may_hold(b""));
    }

    #[test]
    fn a_range_covers_its_parts() {
        let of = |from: &str, to: Option<&str>| KeyRange {
            from: from.into(),
            to: to.map(Into::into),
        };
        let range = of("b", Some("m"));
        for (part, covered) in [
            (of("b", Some("m")), true),
            (of("c", Some("d")), true),
            (of("a", Some("d")), false),
            (of("c", Some("n")), false),
            (of("c", None), false),
        ] {
            assert_eq!(range.covers(Some(&part)), covered, "{part:?}");
        }
        assert!(of("b", None).covers(Some(&range)));
        assert!(!of("b", None).covers(None));
        assert!(!of("", Some("m")).covers(None));
        assert!(of("", None).covers(None));
    }

    #[test]
    fn bounds_are_the_least_and_the_greatest() {
        let range = |from: &str, to: Option<&str>| KeyRange {
            from: from.into(),
            to: to.map(Into::into),
        };
        let mut keys = Keys::new(3);
        assert!(keys.all_in(&range("z", Some("z"))));
        for k in ["m", "c", "x"] {
            keys.add(k.as_bytes());
        }
        assert_eq!(keys.bounds, Some((b"c".to_vec(), b"x".to_vec())));
        assert!(keys.all_in(&range("c", None)));
        assert!(keys.all_in(&range("", Some("x\0"))));
        assert!(!keys.all_in(&range("c", Some("x"))));
        assert!(!keys.all_in(&range("d", None)));
    }
}
