#![allow(clippy::arithmetic_side_effects)]

use super::*;

/// A parsed JSON value, members in order, for checking what the pass keeps.
#[derive(Debug, Clone, PartialEq)]
enum V {
    Obj(Vec<(String, V)>),
    Arr(Vec<V>),
    Leaf(String),
}

fn parse(s: &str) -> V {
    fn value(b: &[u8], i: &mut usize) -> V {
        ws(b, i);
        match b[*i] {
            b'{' => {
                *i += 1;
                let mut m = Vec::new();
                ws(b, i);
                if b[*i] == b'}' {
                    *i += 1;
                    return V::Obj(m);
                }
                loop {
                    ws(b, i);
                    let V::Leaf(k) = string(b, i) else {
                        unreachable!()
                    };
                    ws(b, i);
                    assert_eq!(b[*i], b':');
                    *i += 1;
                    let v = value(b, i);
                    let k = unescape(&k.as_bytes()[1..k.len() - 1]).unwrap();
                    m.retain(|(n, _): &(String, V)| *n != k);
                    m.push((k, v));
                    ws(b, i);
                    *i += 1;
                    if b[*i - 1] == b'}' {
                        return V::Obj(m);
                    }
                }
            }
            b'[' => {
                *i += 1;
                let mut a = Vec::new();
                ws(b, i);
                if b[*i] == b']' {
                    *i += 1;
                    return V::Arr(a);
                }
                loop {
                    a.push(value(b, i));
                    ws(b, i);
                    *i += 1;
                    if b[*i - 1] == b']' {
                        return V::Arr(a);
                    }
                }
            }
            b'"' => string(b, i),
            _ => {
                let s = *i;
                while !matches!(b[*i], b',' | b'}' | b']' | b' ') {
                    *i += 1;
                }
                V::Leaf(String::from_utf8(b[s..*i].to_vec()).unwrap())
            }
        }
    }
    fn string(b: &[u8], i: &mut usize) -> V {
        let s = *i;
        *i += 1;
        while b[*i] != b'"' {
            *i += if b[*i] == b'\\' { 2 } else { 1 };
        }
        *i += 1;
        V::Leaf(String::from_utf8(b[s..*i].to_vec()).unwrap())
    }
    fn ws(b: &[u8], i: &mut usize) {
        while matches!(b[*i], b' ' | b'\n' | b'\t' | b'\r') {
            *i += 1;
        }
    }
    let mut i = 0;
    value(s.as_bytes(), &mut i)
}

/// `Regex.simpleMatch` with `p` also matching `p.*`.
fn glob(p: &[u8], s: &[u8]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some((b'*', rest)) => (0..=s.len()).any(|k| glob(rest, &s[k..])),
        Some((c, rest)) => s.first() == Some(c) && glob(rest, &s[1..]),
    }
}
fn matches(patterns: &[&str], path: &str) -> bool {
    patterns.iter().any(|p| {
        glob(p.as_bytes(), path.as_bytes()) || glob(format!("{p}.*").as_bytes(), path.as_bytes())
    })
}
/// Whether some extension of `path` matches.
fn reaches(patterns: &[&str], path: &str) -> bool {
    fn prefix(p: &[u8], s: &[u8]) -> bool {
        if s.is_empty() {
            return true;
        }
        match p.split_first() {
            None => false,
            Some((b'*', rest)) => prefix(rest, s) || prefix(p, &s[1..]),
            Some((c, rest)) => s.first() == Some(c) && prefix(rest, &s[1..]),
        }
    }
    patterns.iter().any(|p| {
        prefix(p.as_bytes(), path.as_bytes())
            || prefix(format!("{p}.*").as_bytes(), path.as_bytes())
    })
}

/// `XContentMapValues.filter` (automaton form) over [`V`], written from its Java independently
/// of the pass under test. `all`: an ancestor was included, so only excludes still apply.
fn java_filter(
    m: &[(String, V)],
    prefix: &str,
    all: bool,
    inc: &[&str],
    exc: &[&str],
) -> Vec<(String, V)> {
    let mut out = Vec::new();
    for (k, v) in m {
        let path = format!("{prefix}{k}");
        let inc_alive = all || inc.is_empty() || reaches(inc, &path);
        if !inc_alive {
            continue;
        }
        if matches(exc, &path) {
            continue;
        }
        let accepted = all || inc.is_empty() || matches(inc, &path);
        let exc_below = reaches(exc, &format!("{path}."));
        if accepted && !exc_below {
            out.push((k.clone(), v.clone()));
            continue;
        }
        let sub_all = all || accepted;
        match v {
            V::Obj(o) => {
                if !sub_all && !reaches(inc, &format!("{path}.")) {
                    continue;
                }
                let f = java_filter(o, &format!("{path}."), sub_all, inc, exc);
                if accepted || !f.is_empty() {
                    out.push((k.clone(), V::Obj(f)));
                }
            }
            V::Arr(a) => {
                let f = java_list(a, &path, sub_all, accepted, inc, exc);
                if accepted || !f.is_empty() {
                    out.push((k.clone(), V::Arr(f)));
                }
            }
            V::Leaf(_) => {
                if accepted {
                    out.push((k.clone(), v.clone()));
                }
            }
        }
    }
    out
}
fn java_list(a: &[V], path: &str, all: bool, accepted: bool, inc: &[&str], exc: &[&str]) -> Vec<V> {
    let mut out = Vec::new();
    for v in a {
        match v {
            V::Obj(o) => {
                let f = java_filter(o, &format!("{path}."), all, inc, exc);
                if !f.is_empty() {
                    out.push(V::Obj(f));
                }
            }
            V::Arr(x) => {
                let f = java_list(x, path, all, accepted, inc, exc);
                if !f.is_empty() {
                    out.push(V::Arr(f));
                }
            }
            V::Leaf(_) if accepted || all => out.push(v.clone()),
            V::Leaf(_) => {}
        }
    }
    out
}

fn sort(v: V) -> V {
    match v {
        V::Obj(mut m) => {
            m.sort_by(|a, b| a.0.cmp(&b.0));
            V::Obj(m.into_iter().map(|(k, v)| (k, sort(v))).collect())
        }
        V::Arr(a) => V::Arr(a.into_iter().map(sort).collect()),
        l => l,
    }
}

fn pass(src: &str, inc: &[&str], exc: &[&str]) -> Option<String> {
    let f = SourceFilter::new(inc, exc)?;
    let mut out = Vec::new();
    f.filter(src.as_bytes(), &mut out)
        .then(|| String::from_utf8(out).unwrap())
}

/// The property the plugin relies on: filtering what the pass keeps equals filtering the whole.
fn check(src: &str, inc: &[&str], exc: &[&str]) -> String {
    let kept = pass(src, inc, exc).unwrap_or_else(|| src.to_string());
    let V::Obj(whole) = parse(src) else { panic!() };
    let V::Obj(part) = parse(&kept) else { panic!() };
    assert_eq!(
        sort(V::Obj(java_filter(&part, "", false, inc, exc))),
        sort(V::Obj(java_filter(&whole, "", false, inc, exc))),
        "{src} inc {inc:?} exc {exc:?} kept {kept}"
    );
    kept
}

#[test]
fn drops_what_the_filter_drops() {
    let doc = r#"{"@timestamp":"2026-12-16","host":"h1","message":"a long line","status":200}"#;
    assert_eq!(
        check(doc, &["@timestamp", "host"], &[]),
        r#"{"@timestamp":"2026-12-16","host":"h1"}"#
    );
    assert_eq!(
        check(doc, &[], &["message"]),
        r#"{"@timestamp":"2026-12-16","host":"h1","status":200}"#
    );
    assert_eq!(check(doc, &["h*"], &[]), r#"{"host":"h1"}"#);
    let vec = r#"{"title":"t","embedding":[0.5,-1.25,3e2],"meta":{"a":1}}"#;
    assert_eq!(
        check(vec, &[], &["embedding"]),
        r#"{"title":"t","meta":{"a":1}}"#
    );
}

#[test]
fn objects_and_arrays_follow_paths() {
    let doc = r#"{"user":{"name":"n","age":3,"address":{"city":"c","zip":"z"}},"tags":["x","y"],"items":[{"sku":"s","qty":1},{"note":"n"}],"user.flat":1}"#;
    assert_eq!(
        check(doc, &["user.*", "tags"], &[]),
        r#"{"user":{"name":"n","age":3,"address":{"city":"c","zip":"z"}},"tags":["x","y"],"user.flat":1}"#
    );
    assert_eq!(
        check(doc, &["user"], &["user.address"]),
        r#"{"user":{"name":"n","age":3},"user.flat":1}"#
    );
    assert_eq!(
        check(doc, &["items.sku"], &[]),
        r#"{"items":[{"sku":"s"},{}]}"#
    );
    assert_eq!(
        check(doc, &[], &["*.qty", "user.address.zip"]),
        r#"{"user":{"name":"n","age":3,"address":{"city":"c"}},"tags":["x","y"],"items":[{"sku":"s"},{"note":"n"}],"user.flat":1}"#
    );
    check(doc, &["*.city"], &[]);
    check(doc, &["us*"], &["*.zip"]);
    check(doc, &["items"], &["items.note"]);
}

#[test]
fn escaped_names_match_unescaped() {
    let doc = r#"{"h\u006fst":"h1","a\"b":2,"x\\y":3,"tab\tkey":4}"#;
    assert_eq!(check(doc, &["host"], &[]), r#"{"h\u006fst":"h1"}"#);
    check(doc, &[], &["a\"b"]);
    check(doc, &["x\\y"], &[]);
    let all = r#"{"\b\f\n\r\t\/\\\"":1,"k":2}"#;
    assert_eq!(check(all, &[], &["k"]), r#"{"\b\f\n\r\t\/\\\"":1}"#);
    let f = SourceFilter::new(&["a"], &[]).unwrap();
    let mut out = Vec::new();
    for bad in [
        &br#"{"\x":1}"#[..],
        br#"{"\u12":1}"#,
        br#"{"b":[1}}"#,
        br#"{"b":{"c":1]}"#,
        br#"{"b":}"#,
        br#"{"b":"x}"#,
    ] {
        assert!(!f.filter(bad, &mut out), "{}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn keeps_the_source_when_unsure() {
    let f = SourceFilter::new(&["a"], &[]).unwrap();
    let mut out = b"prefix".to_vec();
    for bad in [
        &b"[1,2]"[..],
        b"{\"a\":1",
        b"{\"a\" 1}",
        b"{\"a\":1} x",
        b"\x00\x01",
        b"{\"\\ud800\":1}",
        b"",
    ] {
        assert!(!f.filter(bad, &mut out), "{}", String::from_utf8_lossy(bad));
        assert_eq!(out, b"prefix");
    }
    let deep = format!(
        "{{\"a\":{}1{}}}",
        "[".repeat(MAX_DEPTH + 1),
        "]".repeat(MAX_DEPTH + 1)
    );
    assert!(!f.filter(deep.as_bytes(), &mut out));
    let deep_dropped = format!(
        "{{\"b\":{}1{}}}",
        "{\"c\":".repeat(MAX_DEPTH + 1),
        "}".repeat(MAX_DEPTH + 1)
    );
    assert!(!f.filter(deep_dropped.as_bytes(), &mut out));
    assert!(SourceFilter::new(&[], &[]).is_none());
    assert!(SourceFilter::new(&[&"x".repeat(MAX_PATTERN)], &[]).is_none());
}

#[test]
fn decodes_the_plugin_encoding() {
    let mut b = Vec::new();
    for side in [&["a", "b.*"][..], &["c"][..]] {
        b.extend_from_slice(&(side.len() as u32).to_le_bytes());
        for p in side {
            b.extend_from_slice(&(p.len() as u32).to_le_bytes());
            b.extend_from_slice(p.as_bytes());
        }
    }
    let f = SourceFilter::decode(&b).unwrap();
    let mut out = Vec::new();
    assert!(f.filter(br#"{"a":1,"b":{"x":2,"c":3},"c":4,"d":5}"#, &mut out));
    assert_eq!(out, br#"{"a":1,"b":{"x":2,"c":3}}"#);
    assert!(SourceFilter::decode(&b[..b.len() - 1]).is_none());
    let mut extra = b.clone();
    extra.push(0);
    assert!(SourceFilter::decode(&extra).is_none());
    assert!(SourceFilter::decode(&[0; 8]).is_none());
    assert!(SourceFilter::decode(&[1, 0, 0, 0, 1, 0, 0, 0, 0xff, 0, 0, 0, 0]).is_none());
}

#[test]
fn random_documents_and_patterns() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    const NAMES: [&str; 6] = ["a", "b", "ab", "a.b", "c", "x\\u0079"];
    fn gen(next: &mut dyn FnMut(u64) -> u64, depth: u32) -> String {
        match if depth > 3 { 3 } else { next(5) } {
            0 => {
                let n = next(4);
                let members: Vec<String> = (0..n)
                    .map(|_| format!("\"{}\":{}", NAMES[next(6) as usize], gen(next, depth + 1)))
                    .collect();
                format!("{{{}}}", members.join(","))
            }
            1 => {
                let n = next(4);
                let items: Vec<String> = (0..n).map(|_| gen(next, depth + 1)).collect();
                format!("[{}]", items.join(", "))
            }
            2 => "\"s}]{[\\\"\"".to_string(),
            _ => ["1", "-2.5e3", "true", "null"][next(4) as usize].to_string(),
        }
    }
    const PATTERNS: [&str; 10] = [
        "a", "b", "a.b", "a*", "*b", "*", "a.*", "*.c", "xy", "c.a.b",
    ];
    for _ in 0..4000 {
        let doc = loop {
            let d = gen(&mut next, 0);
            if d.starts_with('{') {
                break d;
            }
        };
        let pick = |next: &mut dyn FnMut(u64) -> u64| -> Vec<&str> {
            (0..next(3)).map(|_| PATTERNS[next(10) as usize]).collect()
        };
        let inc = pick(&mut next);
        let exc = pick(&mut next);
        check(&doc, &inc, &exc);
    }
}
