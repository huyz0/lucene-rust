//! Differential test for the `org.apache.lucene.util` primitives against
//! Lucene 10.5.0: replays `fixtures/data/util_primitives/cases.txt` (written
//! by `fixtures/src/GenUtilPrimitives.java`) -- BitUtil, MathUtil,
//! NumericUtils, SmallFloat, StringHelper (MurmurHash3, the `randomId`
//! stream under `tests.seed`), Version parsing, and random FixedBitSet
//! operation scripts checked after every step.
//!
//! Everything is bit-exact except `MathUtil.log(double, double)` and the
//! inverse hyperbolics, which go through Java's `Math.log`/`Math.sqrt` (a
//! HotSpot intrinsic allowed 1 ulp of error): those are held to 1 ulp.

use lucene_util::fixed_bit_set::FixedBitSet;
use lucene_util::string_helper::{self, IdGenerator};
use lucene_util::version::Version;
use lucene_util::{bit_util, math_util, numeric_utils as nu, small_float as sf};

fn cases() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/util_primitives/cases.txt"
    ))
    .expect("run scripts/gen-fixtures.sh --only GenUtilPrimitives")
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".into();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn d(bits: &str) -> f64 {
    f64::from_bits(bits.parse::<i64>().unwrap() as u64)
}

fn within_one_ulp(got: f64, want: f64) -> bool {
    if got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan()) {
        return true;
    }
    // Infinity borders both the largest finite value and a NaN payload.
    got.is_finite()
        && want.is_finite()
        && got.is_sign_negative() == want.is_sign_negative()
        && got.to_bits().abs_diff(want.to_bits()) <= 1
}

#[test]
fn ulp_tolerance_preserves_sign_and_nonfinite_classes() {
    for sign in [1.0, -1.0] {
        let inf = sign * f64::INFINITY;
        let nan = f64::from_bits(inf.to_bits() + 1);
        assert!(within_one_ulp(inf, inf));
        assert!(within_one_ulp(nan, f64::NAN));
        assert!(!within_one_ulp(inf, nan));
        assert!(!within_one_ulp(sign * f64::MAX, inf));
        assert!(within_one_ulp(sign * f64::from_bits(1), sign * 0.0));
        assert!(within_one_ulp(sign * (1.0 + f64::EPSILON), sign));
        assert!(!within_one_ulp(sign * (1.0 + 2.0 * f64::EPSILON), sign));
    }
    assert!(!within_one_ulp(-0.0, 0.0));
}

#[test]
fn fixture_hex_distinguishes_empty_from_zero() {
    for encoded in ["-", "00", "0001ff"] {
        assert_eq!(hex(&unhex(encoded)), encoded);
    }
}

struct Case<'a> {
    number: usize,
    line: &'a str,
}

impl Case<'_> {
    #[track_caller]
    fn check<L: std::fmt::Debug + PartialEq<R>, R: std::fmt::Debug>(&self, got: L, want: R) {
        assert_eq!(got, want, "line {}: {}", self.number, self.line);
    }

    #[track_caller]
    fn check_ulp(&self, got: f64, want: f64) {
        assert!(
            within_one_ulp(got, want),
            "line {}: {}. Rust {got:?} ({:#018x}), Java {want:?} ({:#018x})",
            self.number,
            self.line,
            got.to_bits(),
            want.to_bits()
        );
    }
}

/// Sign-extends two's-complement big-endian bytes to `n` bytes, so a
/// minimal `BigInteger.toByteArray()` compares with a padded one.
fn sign_extend(b: &[u8], n: usize) -> Vec<u8> {
    let fill = if b.first().is_some_and(|x| x & 0x80 != 0) {
        0xff
    } else {
        0
    };
    let mut v = vec![fill; n.saturating_sub(b.len())];
    v.extend_from_slice(b);
    v
}

fn opt_i(v: Option<usize>) -> String {
    v.map_or("-1".into(), |x| x.to_string())
}

fn fbs_to_hex(s: &FixedBitSet) -> String {
    let bytes: Vec<u8> = s.words().iter().flat_map(|w| w.to_be_bytes()).collect();
    hex(&bytes)
}

fn fbs_from_hex(h: &str, num_bits: usize) -> FixedBitSet {
    let b = unhex(h);
    let words = b
        .chunks(8)
        .map(|c| u64::from_be_bytes(c.try_into().unwrap()))
        .collect();
    FixedBitSet::from_words(words, num_bits)
}

#[test]
fn util_primitives_match_lucene() {
    let text = cases();
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    let mut ids = None;
    let mut consts = std::collections::BTreeSet::new();
    let mut previous_version = None;
    let mut zigzag_input = None;
    // FixedBitSet script state.
    let mut a = FixedBitSet::new(1);
    let mut b = FixedBitSet::new(1);
    let mut num_bits = 1usize;

    for (ln, line) in text.lines().enumerate() {
        let p: Vec<&str> = line.split(' ').collect();
        let case = Case {
            number: ln + 1,
            line,
        };
        let i64_ = |k: usize| p[k].parse::<i64>().unwrap();
        let i32_ = |k: usize| p[k].parse::<i32>().unwrap();
        let us = |k: usize| p[k].parse::<usize>().unwrap();
        if zigzag_input.is_some() {
            case.check(p[0], "zz");
        }
        *counts.entry(p[0]).or_default() += 1;
        match p[0] {
            // --- BitUtil ---
            "interleave" => case.check(bit_util::interleave(i32_(1), i32_(2)), i64_(3)),
            "deinterleave" => case.check(bit_util::deinterleave(i64_(1)), i64_(2)),
            "flipflop" => case.check(bit_util::flip_flop(i64_(1)), i64_(2)),
            "nhp32" => case.check(bit_util::next_highest_power_of_two_i32(i32_(1)), i32_(2)),
            "nhp64" => case.check(bit_util::next_highest_power_of_two_i64(i64_(1)), i64_(2)),
            "izp" => {
                // GenUtilPrimitives reuses this input for the int overload in the next row.
                zigzag_input = Some(i32_(1));
                case.check(bit_util::is_zero_or_power_of_two(i32_(1)).to_string(), p[2]);
            }
            "zz" => {
                let v = zigzag_input.take().expect("zz must follow izp");
                case.check(bit_util::zig_zag_encode_i32(v) as i32, i32_(3));
                case.check(bit_util::zig_zag_encode(i64_(1)) as i64, i64_(2));
            }
            // --- MathUtil ---
            "log" => {
                let want = if p[3] == "ERR" { None } else { Some(i32_(3)) };
                case.check(math_util::log_long(i64_(1), i32_(2)), want);
            }
            "gcd" => case.check(math_util::gcd(i64_(1), i64_(2)), i64_(3)),
            "logd" => case.check_ulp(math_util::log_double(d(p[1]), d(p[2])), d(p[3])),
            "asinh" => case.check_ulp(math_util::asinh(d(p[1])), d(p[2])),
            "acosh" => case.check_ulp(math_util::acosh(d(p[1])), d(p[2])),
            "atanh" => case.check_ulp(math_util::atanh(d(p[1])), d(p[2])),
            "sumrel" => case.check(
                math_util::sum_relative_error_bound(i32_(1)).to_bits(),
                d(p[2]).to_bits(),
            ),
            "sumup" => case.check(
                math_util::sum_upper_bound(d(p[1]), i32_(2)).to_bits(),
                d(p[3]).to_bits(),
            ),
            "umin" => case.check(math_util::unsigned_min(i32_(1), i32_(2)), i32_(3)),
            // --- NumericUtils ---
            "d2sl" => case.check(nu::double_to_sortable_long(d(p[1])), i64_(2)),
            "sl2d" => case.check(
                nu::sortable_long_to_double(i64_(1)).to_bits() as i64,
                i64_(2),
            ),
            "f2si" => case.check(
                nu::float_to_sortable_int(f32::from_bits(i32_(1) as u32)),
                i32_(2),
            ),
            "i2sb" => {
                let mut buf = [0u8; 4];
                nu::int_to_sortable_bytes(i32_(1), &mut buf, 0);
                case.check(hex(&buf), p[2]);
                case.check(nu::sortable_bytes_to_int(&buf, 0), i32_(1));
            }
            "l2sb" => {
                let mut buf = [0u8; 8];
                nu::long_to_sortable_bytes(i64_(1), &mut buf, 0);
                case.check(hex(&buf), p[2]);
                case.check(nu::sortable_bytes_to_long(&buf, 0), i64_(1));
            }
            "bi2sb" => {
                let size = us(2);
                let mut buf = vec![0u8; size];
                let got = nu::big_int_to_sortable_bytes(&unhex(p[1]), size, &mut buf, 0)
                    .map(|()| hex(&buf))
                    .unwrap_or_else(|_| "ERR".into());
                case.check(got, p[3]);
            }
            "sb2bi" => {
                let enc = unhex(p[1]);
                let got = nu::sortable_bytes_to_big_int(&enc, 0, enc.len());
                case.check(got, sign_extend(&unhex(p[2]), enc.len()));
            }
            "add" | "sub" => {
                let (bpd, dim) = (us(1), us(2));
                let (x, y) = (unhex(p[3]), unhex(p[4]));
                let mut r = vec![0u8; bpd];
                let res = if p[0] == "add" {
                    nu::add(bpd, dim, &x, &y, &mut r)
                } else {
                    nu::subtract(bpd, dim, &x, &y, &mut r)
                };
                let got = res.map(|()| hex(&r)).unwrap_or_else(|_| "ERR".into());
                case.check(got, p[5]);
            }
            // --- SmallFloat ---
            "b315" => case.check(sf::byte315_to_float(us(1) as u8).to_bits() as i32, i32_(2)),
            "b2f" => case.check(
                sf::byte_to_float(us(1) as u8, p[2].parse().unwrap(), i32_(3)).to_bits() as i32,
                i32_(4),
            ),
            "b42i" => case.check(sf::byte4_to_int(us(1) as u8) as i64, i64_(2)),
            "f315" => case.check(
                sf::float_to_byte315(f32::from_bits(i32_(1) as u32)) as usize,
                us(2),
            ),
            "f2b" => case.check(
                sf::float_to_byte(
                    f32::from_bits(i32_(1) as u32),
                    p[2].parse().unwrap(),
                    i32_(3),
                ) as usize,
                us(4),
            ),
            "l2i4" => case.check(sf::long_to_int4(i64_(1) as u64) as i64, i64_(2)),
            "i42l" => case.check(sf::int4_to_long(i32_(1) as u32) as i64, i64_(2)),
            "i2b4" => case.check(sf::int_to_byte4(i32_(1) as u32) as usize, us(2)),
            // --- StringHelper ---
            "mm32" => case.check(
                string_helper::murmurhash3_x86_32(&unhex(p[1]), i32_(2)),
                i32_(3),
            ),
            "mm128" => case.check(
                string_helper::murmurhash3_x64_128(&unhex(p[1]), i32_(2)),
                [i64_(3), i64_(4)],
            ),
            "mm128d" => case.check(
                string_helper::murmurhash3_x64_128_default(&unhex(p[1])),
                [i64_(2), i64_(3)],
            ),
            "bdiff" => {
                let got = string_helper::bytes_difference(&unhex(p[1]), &unhex(p[2]));
                case.check(got.map_or("ERR".into(), |v| v.to_string()), p[3]);
                let skl = string_helper::sort_key_length(&unhex(p[1]), &unhex(p[2]));
                case.check(skl, got.map(|v| v + 1));
            }
            "sw" => case.check(
                string_helper::starts_with(&unhex(p[1]), &unhex(p[2])).to_string(),
                p[3],
            ),
            "ew" => case.check(
                string_helper::ends_with(&unhex(p[1]), &unhex(p[2])).to_string(),
                p[3],
            ),
            "id" => {
                let (seed, g) =
                    ids.get_or_insert_with(|| (p[1], IdGenerator::from_tests_seed(p[1]).unwrap()));
                case.check(*seed, p[1]);
                case.check(counts["id"] - 1, us(2));
                case.check(hex(&g.next_id()), p[3]);
            }
            "idstr" => case.check(
                string_helper::id_to_string(Some(&unhex(p[1]))),
                p[2..].join(" "),
            ),
            // --- Version ---
            "vparse" | "vlenient" => {
                let s = if p[1] == "<empty>" { "" } else { p[1] };
                let got = if p[0] == "vparse" {
                    Version::parse(s)
                } else {
                    Version::parse_leniently(s)
                };
                let got = match got {
                    Ok(v) => format!(
                        "{} {} {} {} {v}",
                        v.major(),
                        v.minor(),
                        v.bugfix(),
                        v.prerelease()
                    ),
                    Err(e) => format!("ERR {e}"),
                };
                case.check(got, p[2..].join(" "));
            }
            "vconst" => {
                assert!(consts.insert(p[1]), "duplicate version constant: {line}");
                let v = match p[1] {
                    "LATEST" => Version::LATEST,
                    "LUCENE_CURRENT" => Version::LUCENE_CURRENT,
                    name => {
                        Version::ALL
                            .iter()
                            .find(|(n, _)| *n == name)
                            .unwrap_or_else(|| {
                                panic!("unknown version constant at line {}: {line}", case.number)
                            })
                            .1
                    }
                };
                case.check(v.to_string(), p[2]);
                case.check(v.encoded_value(), i32_(3));
                let ordering = previous_version
                    .replace(v)
                    .map_or_else(|| "-".to_owned(), |prev| v.on_or_after(prev).to_string());
                case.check(ordering, p[4]);
            }
            "vmin" => case.check(Version::MIN_SUPPORTED_MAJOR, i32_(1)),
            // --- FixedBitSet scripts ---
            "fbs" => {
                num_bits = us(1);
                a = FixedBitSet::new(num_bits);
                b = FixedBitSet::new(num_bits);
            }
            "set" => a.set(us(1)),
            "clear" => a.clear(us(1)),
            "getAndSet" => case.check(a.get_and_set(us(1)).to_string(), p[2]),
            "getAndClear" => case.check(a.get_and_clear(us(1)).to_string(), p[2]),
            "flip" => a.flip(us(1)),
            "flipRange" => a.flip_range(us(1), us(2)),
            "setRange" => a.set_range(us(1), us(2)),
            "clearRange" => a.clear_range(us(1), us(2)),
            "prevSetBit" => case.check(opt_i(a.prev_set_bit(us(1))), p[2]),
            "nextSetBit" => {
                let want = if p[2] == "2147483647" { "-1" } else { p[2] };
                case.check(opt_i(a.next_set_bit(us(1))), want);
            }
            "nextSetBitRange" | "nextClearBitRange" if us(1) >= us(2) => case.check(p[3], "-"),
            "nextSetBitRange" => {
                let want = if p[3] == "2147483647" { "-1" } else { p[3] };
                case.check(opt_i(a.next_set_bit_in_range(us(1), us(2))), want);
            }
            "nextClearBit" => {
                let want = if p[2] == "2147483647" { "-1" } else { p[2] };
                case.check(opt_i(a.next_clear_bit(us(1))), want);
            }
            "nextClearBitRange" => {
                let want = if p[3] == "2147483647" { "-1" } else { p[3] };
                case.check(opt_i(a.next_clear_bit_in_range(us(1), us(2))), want);
            }
            "cardRange" => case.check(a.cardinality_range(us(1), us(2)), us(3)),
            "bset" => b = fbs_from_hex(p[1], num_bits),
            "counts" => {
                let got = format!(
                    "{} {} {} {}",
                    FixedBitSet::union_count(&a, &b),
                    FixedBitSet::and_not_count(&a, &b),
                    FixedBitSet::intersection_count(&a, &b),
                    a.intersects(&b)
                );
                case.check(got, p[1..].join(" "));
            }
            "xor" => a.xor(&b),
            "orRange" => FixedBitSet::or_range(&b, us(1), &mut a, us(2), us(3)),
            "andRange" => FixedBitSet::and_range(&b, us(1), &mut a, us(2), us(3)),
            "orMask" => a.or_mask(us(1), i64_(2) as u64, us(3)),
            "state" => {
                let got = format!(
                    "{} {} {} {}",
                    a.cardinality(),
                    a.approximate_cardinality(),
                    a.java_hash_code(),
                    a.scan_is_empty()
                );
                case.check(got, p[1..].join(" "));
            }
            "intoArray" => {
                let mut arr = vec![0i32; num_bits];
                let n = a.into_array(us(1), us(2), 7, &mut arr);
                let got = if n == 0 {
                    "-".to_string()
                } else {
                    arr[..n]
                        .iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                case.check(format!("{n} {got}"), p[3..].join(" "));
                let mut seen = Vec::new();
                a.for_each_in_range(us(1), us(2), 7, |x| seen.push(x));
                case.check(seen, arr[..n].to_vec());
            }
            "intoArrayCap" => {
                // An array with less room than the range holds bits for.
                let mut arr = vec![0i32; us(3)];
                let n = a.into_array(us(1), us(2), 7, &mut arr);
                let got = if n == 0 {
                    "-".to_string()
                } else {
                    arr[..n]
                        .iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                case.check(format!("{n} {got}"), p[4..].join(" "));
            }
            "ensureCapacity" => {
                let g = FixedBitSet::ensure_capacity(a.clone(), us(1));
                case.check(format!("{} {}", g.len(), g.cardinality()), p[2..].join(" "));
            }
            "sum" => case.check(
                format!("{} {}", a.java_hash_code(), a.cardinality()),
                p[1..].join(" "),
            ),
            "words" => case.check(fbs_to_hex(&a), p[1]),
            other => panic!("unknown op {other} at line {}: {line}", case.number),
        }
    }
    assert!(zigzag_input.is_none(), "missing zz row after izp");
    assert_eq!(
        consts.len(),
        Version::ALL.len() + 2,
        "every Java constant is ported"
    );
    for (op, min) in [
        ("zz", 200),
        ("mm128", 150),
        ("fbs", 40),
        ("intoArrayCap", 14),
        ("vparse", 39),
        ("id", 20),
        ("words", 40),
    ] {
        assert!(
            counts.get(op).copied().unwrap_or(0) >= min,
            "{op}: {counts:?}"
        );
    }
}
