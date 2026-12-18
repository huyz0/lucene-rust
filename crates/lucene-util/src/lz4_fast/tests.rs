#![cfg(test)]
// The arithmetic gate is about values read off disk; a test's `i + 1` is
// not one. See docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

use super::*;

/// One sequence the byte-at-a-time way: the next `(s, d)`, or `None` where a
/// checked decoder would stop (the block's end, a corrupt or short input).
fn reference_step(
    src: &[u8],
    s: usize,
    dest: &mut [u8],
    d: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let token = *src.get(s)? as usize;
    let mut s = s + 1;
    let mut lit = token >> 4;
    if lit == 15 {
        loop {
            let b = *src.get(s)? as usize;
            s += 1;
            lit += b;
            if b != 255 {
                break;
            }
        }
    }
    if s + lit > src.len() || d + lit > end {
        return None;
    }
    dest[d..d + lit].copy_from_slice(&src[s..s + lit]);
    let (s, d) = (s + lit, d + lit);
    if d >= end {
        return None;
    }
    let dec = u16::from_le_bytes([*src.get(s)?, *src.get(s + 1)?]) as usize;
    let mut s = s + 2;
    if dec == 0 || dec > d {
        return None;
    }
    let mut ml = token & 15;
    if ml == 15 {
        loop {
            let b = *src.get(s)? as usize;
            s += 1;
            ml += b;
            if b != 255 {
                break;
            }
        }
    }
    let ml = ml + 4;
    if d + ml > end {
        return None;
    }
    for i in 0..ml {
        dest[d + i] = dest[d - dec + i];
    }
    Some((s, d + ml))
}

/// Runs [`decode_common`] from `(s, d)` and checks it against
/// [`reference_step`]: it must stop on a sequence boundary the reference
/// reaches, with the same bytes before it, and not past `end`.
fn check(src: &[u8], s: usize, start: &[u8], d: usize, end: usize) -> (usize, usize) {
    let mut got = start.to_vec();
    let (gs, gd) = decode_common(src, s, &mut got, d, end);
    assert!(gs <= src.len() && gd <= end, "stopped out of range");
    let mut want = start.to_vec();
    let (mut rs, mut rd) = (s, d);
    while (rs, rd) != (gs, gd) {
        assert!(
            rd < gd,
            "stopped off a sequence boundary: {rs}/{rd} vs {gs}/{gd}"
        );
        (rs, rd) = reference_step(src, rs, &mut want, rd, end)
            .unwrap_or_else(|| panic!("decoded a sequence the reference refuses at {rs}/{rd}"));
    }
    assert_eq!(got[..gd], want[..gd]);
    // Nothing written outside the output range.
    assert_eq!(got[end..], start[end..]);
    (gs, gd)
}

/// A block of `n` sequences built from `pick`: (literals, match length,
/// distance), with a long literal tail so every sequence has room.
fn block(seqs: &[(usize, usize, usize)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (k, &(lit, ml, dec)) in seqs.iter().enumerate() {
        let m = ml - 4;
        let token = (lit.min(15) << 4) | m.min(15);
        out.push(token as u8);
        if lit >= 15 {
            let mut r = lit - 15;
            while r >= 255 {
                out.push(255);
                r -= 255;
            }
            out.push(r as u8);
        }
        out.extend((0..lit).map(|i| (k * 7 + i) as u8));
        out.extend_from_slice(&(dec as u16).to_le_bytes());
        if m >= 15 {
            let mut r = m - 15;
            while r >= 255 {
                out.push(255);
                r -= 255;
            }
            out.push(r as u8);
        }
    }
    out
}

#[test]
fn common_sequences_decode_as_bytes_would() {
    let dict: Vec<u8> = (0..=255).collect();
    for dec in [8usize, 15, 16, 17, 31, 32, 33, 64, 200] {
        for ml in [4usize, 18, 19, 20, 32, 64, 65, 300] {
            for lit in [0usize, 1, 14, 15, 40] {
                let seqs = vec![(lit, ml, dec); 6];
                let mut src = block(&seqs);
                src.extend([0xF0, 200]);
                src.extend(std::iter::repeat_n(9, 215));
                let mut start = dict.clone();
                let total = 6 * (lit + ml) + 215;
                start.resize(dict.len() + total + 100, 0xEE);
                let end = dict.len() + total;
                let (_, d) = check(&src, 0, &start, dict.len(), end);
                let common =
                    lit < 15 && (ml < 19 && dec >= 16 || (19..=64).contains(&ml) && dec >= 32);
                assert_eq!(d > dict.len(), common, "lit {lit} ml {ml} dec {dec}");
            }
        }
    }
}

#[test]
fn stops_before_the_margins() {
    for (lit, ml, dec) in [(3, 18, 16), (14, 64, 64), (14, 18, 16), (0, 64, 32)] {
        let src = block(&vec![(lit, ml, dec); 40]);
        let dict = vec![1u8; 64];
        for end_room in [0usize, 1, 45, 46, 47, 77, 78, 79, 80, 81, 158, 159, 200] {
            for cut in [src.len(), src.len() - 1, 17, 18, 19, 31, 32, 33, 40] {
                let mut start = dict.clone();
                start.resize(64 + 40 * (lit + ml) + 200, 0xEE);
                let end = (64 + end_room).min(start.len());
                check(&src[..cut.min(src.len())], 0, &start, 64, end);
            }
        }
    }
    let src = block(&[(3, 18, 16)]);
    // Positions outside the slices are returned as they are.
    let mut dest = [0u8; 8];
    assert_eq!(
        decode_common(&src, src.len() + 1, &mut dest, 0, 8),
        (src.len() + 1, 0)
    );
    assert_eq!(decode_common(&src, 0, &mut dest, 9, 8), (0, 9));
    assert_eq!(decode_common(&src, 0, &mut dest, 0, 9), (0, 0));
}

#[test]
fn random_bytes_never_decode_what_the_reference_refuses() {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let rounds = if cfg!(miri) { 20 } else { 3000 };
    for _ in 0..rounds {
        let len = 32 + (next() % 200) as usize;
        let mut src: Vec<u8> = (0..len).map(|_| next() as u8).collect();
        // Bias toward the common shape so many sequences are taken.
        for b in src.iter_mut().step_by(3) {
            *b &= 0x7E;
        }
        let pre = (next() % 300) as usize;
        let mut start: Vec<u8> = (0..pre + 600).map(|_| next() as u8).collect();
        let end = pre + (next() % 500) as usize;
        start.truncate(end + 50);
        check(&src, 0, &start, pre, end);
    }
}

#[test]
fn resumes_after_a_literal_run_with_multiple_length_bytes() {
    // A 270-byte literal uses both a 255 extension and a terminating zero.
    // Both matches point back to the very first literal.
    let mut src = block(&[(270, 4, 270), (0, 16, 274)]);
    src.extend([0xf0, 49]);
    src.extend([9; 64]);
    let mut dest = [0xee; 354];
    let end = dest.len();

    assert_eq!(decode_common(&src, 0, &mut dest, 0, end), (0, 0));
    let (s, d) = reference_step(&src, 0, &mut dest, 0, end).unwrap();
    assert_eq!((s, d), (275, 274));
    assert_eq!(&dest[270..274], &[0, 1, 2, 3]);

    let (s, d) = decode_common(&src, s, &mut dest, d, end);
    assert_eq!((s, d), (278, 290));
    assert_eq!(&dest[274..290], &dest[..16]);
    assert_eq!(reference_step(&src, s, &mut dest, d, end), None);
    assert_eq!(&dest[d..], &[9; 64]);
}
