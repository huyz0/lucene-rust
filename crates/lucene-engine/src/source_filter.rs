//! `_source` includes and excludes applied to a hit's JSON before it leaves native code.
//!
//! OpenSearch filters a hit's `_source` by parsing it into a map, filtering the map
//! (`XContentMapValues.filter`) and writing the map back out: 1 µs for a 1 KB log line, 40 µs
//! for a document with a 768-dimension vector the request excludes. This pass drops, in one walk
//! over the bytes, every member the filter would drop no matter what, and copies the rest as
//! stored. OpenSearch still filters what arrives, but over the few bytes that are left.
//!
//! What it keeps is a superset of what the filter keeps, member for member, so filtering it
//! returns exactly what filtering the whole `_source` returns. Where it is unsure (a value it
//! cannot parse, an object nested past [`MAX_DEPTH`], content that is not JSON) it keeps the
//! `_source` unchanged.
//!
//! # Matching
//!
//! As `XContentMapValues.filter` with case-sensitive patterns: a pattern is a glob (`*` matches
//! any run of characters, dots included) over a member's dotted path, and `p` also matches
//! everything under `p` (`p.*`). A member is dropped when no include can match it or anything
//! under it, or when an exclude matches it. Both are tracked as the set of pattern positions
//! still reachable after the path's bytes, so a member costs one step per byte of its name.

/// Objects and arrays nested deeper than this keep the `_source` as it is.
pub const MAX_DEPTH: usize = 128;

/// A filter's patterns past this length keep the `_source` as it is (positions are bit sets).
const MAX_PATTERN: usize = 126;

/// One glob, as the positions of its bytes.
#[derive(Debug, Clone)]
struct Glob {
    bytes: Vec<u8>,
}

impl Glob {
    /// The positions reachable from `from` without reading a byte: past each `*`.
    fn close(&self, mut set: u128) -> u128 {
        let mut i = 0;
        while i < self.bytes.len() {
            if set & (1 << i) != 0 && self.bytes[i] == b'*' {
                set |= 1 << (i + 1);
            }
            i += 1;
        }
        set
    }

    fn start(&self) -> u128 {
        self.close(1)
    }

    fn step(&self, set: u128, c: u8) -> u128 {
        let mut next = 0u128;
        let mut rest = set;
        while rest != 0 {
            let i = rest.trailing_zeros() as usize;
            rest &= rest - 1;
            match self.bytes.get(i) {
                Some(b'*') => next |= 1 << i,
                Some(&b) if b == c => next |= 1 << (i + 1),
                _ => {}
            }
        }
        self.close(next)
    }

    fn accepts(&self, set: u128) -> bool {
        set & (1 << self.bytes.len()) != 0
    }
}

/// The patterns of one side (includes or excludes), each also as `p.*`.
#[derive(Debug, Clone)]
struct Side {
    globs: Vec<Glob>,
}

/// Where a path stands against one side: per glob, its reachable positions.
type State = Vec<u128>;

impl Side {
    fn new(patterns: &[&str]) -> Option<Self> {
        let mut globs = Vec::with_capacity(patterns.len() * 2);
        for p in patterns {
            if p.len() + 2 > MAX_PATTERN {
                return None;
            }
            globs.push(Glob {
                bytes: p.as_bytes().to_vec(),
            });
            let mut under = p.as_bytes().to_vec();
            under.extend_from_slice(b".*");
            globs.push(Glob { bytes: under });
        }
        Some(Side { globs })
    }

    fn start(&self) -> State {
        self.globs.iter().map(Glob::start).collect()
    }

    fn step(&self, state: &mut State, bytes: &[u8]) {
        for (g, s) in self.globs.iter().zip(state.iter_mut()) {
            for &c in bytes {
                if *s == 0 {
                    break;
                }
                *s = g.step(*s, c);
            }
        }
    }

    fn alive(state: &State) -> bool {
        state.iter().any(|&s| s != 0)
    }

    fn accepts(&self, state: &State) -> bool {
        self.globs.iter().zip(state).any(|(g, &s)| g.accepts(s))
    }
}

/// A request's `_source` includes and excludes.
#[derive(Debug, Clone)]
pub struct SourceFilter {
    /// None: no includes, everything is included.
    include: Option<Side>,
    exclude: Side,
}

impl SourceFilter {
    /// The filter, or None when it drops nothing (no patterns) or a pattern is too long to track.
    pub fn new(includes: &[&str], excludes: &[&str]) -> Option<Self> {
        if includes.is_empty() && excludes.is_empty() {
            return None;
        }
        let include = if includes.is_empty() {
            None
        } else {
            Some(Side::new(includes)?)
        };
        Some(SourceFilter {
            include,
            exclude: Side::new(excludes)?,
        })
    }

    /// Decodes the patterns the plugin sends: `u32` include count, each as `u32` length and UTF-8
    /// bytes, then the excludes the same way, little-endian.
    pub fn decode(mut bytes: &[u8]) -> Option<Self> {
        fn u32_at(b: &mut &[u8]) -> Option<usize> {
            let (head, rest) = b.split_first_chunk::<4>()?;
            *b = rest;
            usize::try_from(u32::from_le_bytes(*head)).ok()
        }
        fn side<'a>(b: &mut &'a [u8]) -> Option<Vec<&'a str>> {
            let n = u32_at(b)?;
            let mut out = Vec::with_capacity(n.min(64));
            for _ in 0..n {
                let len = u32_at(b)?;
                let (p, rest) = b.split_at_checked(len)?;
                *b = rest;
                out.push(std::str::from_utf8(p).ok()?);
            }
            Some(out)
        }
        let includes = side(&mut bytes)?;
        let excludes = side(&mut bytes)?;
        if !bytes.is_empty() {
            return None;
        }
        SourceFilter::new(&includes, &excludes)
    }

    /// Writes `source` with the members the filter is sure to drop left out to `out`, and returns
    /// true; or returns false, `out` as it was, when `source` should be kept whole.
    pub fn filter(&self, source: &[u8], out: &mut Vec<u8>) -> bool {
        let mark = out.len();
        let mut w = Walk {
            b: source,
            i: 0,
            f: self,
            key: Vec::new(),
        };
        w.ws();
        if w.peek() != Some(b'{') {
            return false;
        }
        let inc = self.include.as_ref().map(Side::start);
        let exc = self.exclude.start();
        let ok = w.object(out, inc.as_ref(), Some(&exc), 0).is_some() && {
            w.ws();
            w.i == source.len()
        };
        if !ok {
            out.truncate(mark);
        }
        ok
    }
}

struct Walk<'a> {
    b: &'a [u8],
    i: usize,
    f: &'a SourceFilter,
    /// The member name being read, unescaped.
    key: Vec<u8>,
}

impl Walk<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn ws(&mut self) {
        while let Some(b' ' | b'\n' | b'\r' | b'\t') = self.peek() {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        self.ws();
        (self.peek()? == c).then(|| self.i += 1)
    }

    /// An object at `self.i`, members filtered. `inc`: the include state at its path (None: all
    /// included); `exc`: the exclude state (None: no exclude can match below).
    fn object(
        &mut self,
        out: &mut Vec<u8>,
        inc: Option<&State>,
        exc: Option<&State>,
        depth: usize,
    ) -> Option<()> {
        if depth >= MAX_DEPTH {
            return None;
        }
        self.eat(b'{')?;
        out.push(b'{');
        let mut first = true;
        self.ws();
        if self.peek()? == b'}' {
            self.i += 1;
            out.push(b'}');
            return Some(());
        }
        loop {
            self.ws();
            let key_start = self.i;
            self.key_into()?;
            let key_end = self.i;
            self.eat(b':')?;
            self.ws();
            self.member(out, &mut first, key_start..key_end, inc, exc, depth)?;
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    out.push(b'}');
                    return Some(());
                }
                _ => return None,
            }
        }
    }

    /// One member, its name in `self.key` and its raw bytes at `key`: written, filtered or left out.
    fn member(
        &mut self,
        out: &mut Vec<u8>,
        first: &mut bool,
        key: std::ops::Range<usize>,
        inc: Option<&State>,
        exc: Option<&State>,
        depth: usize,
    ) -> Option<()> {
        let f = self.f;
        let inc = inc.map(|s| {
            let mut s = s.clone();
            f.include
                .as_ref()
                .expect("an include state has includes")
                .step(&mut s, &self.key);
            s
        });
        if inc.as_ref().is_some_and(|s| !Side::alive(s)) {
            return self.skip(depth);
        }
        let exc = exc.map(|s| {
            let mut s = s.clone();
            f.exclude.step(&mut s, &self.key);
            s
        });
        if exc.as_ref().is_some_and(|s| f.exclude.accepts(s)) {
            return self.skip(depth);
        }
        let included = match (&inc, &f.include) {
            (None, _) => true,
            (Some(s), Some(side)) => side.accepts(s),
            (Some(_), None) => true,
        };
        // Past a '.': what the members below this one start from.
        let below = |state: Option<State>, side: Option<&Side>| -> Option<State> {
            let mut s = state?;
            side?.step(&mut s, b".");
            Side::alive(&s).then_some(s)
        };
        let exc_below = below(exc, Some(&f.exclude));
        let write_name = |out: &mut Vec<u8>, first: &mut bool, b: &[u8]| {
            if !*first {
                out.push(b',');
            }
            *first = false;
            out.extend_from_slice(&b[key.start..key.end]);
            out.push(b':');
        };
        if included && exc_below.is_none() {
            // Kept whole: no exclude reaches anything below.
            write_name(out, first, self.b);
            return self.copy(out, depth);
        }
        // Everything below is included once this member is; otherwise the includes go on.
        let inc_below = if included {
            None
        } else {
            match below(inc, f.include.as_ref()) {
                Some(s) => Some(s),
                // No include reaches below: an object or array is dropped, a leaf too.
                None => return self.skip(depth),
            }
        };
        match self.peek()? {
            b'{' => {
                write_name(out, first, self.b);
                self.object(out, inc_below.as_ref(), exc_below.as_ref(), depth + 1)
            }
            b'[' => {
                write_name(out, first, self.b);
                self.array(out, inc_below.as_ref(), exc_below.as_ref(), depth + 1)
            }
            // Kept even where the filter drops it (an include reaches below, but this is no
            // object): which member wins a repeated name depends on what comes after, so only
            // the path decides what this pass drops.
            _ => {
                write_name(out, first, self.b);
                self.copy(out, depth)
            }
        }
    }

    /// An array whose members inherit the path; objects in it go one level down (`path.`).
    fn array(
        &mut self,
        out: &mut Vec<u8>,
        inc: Option<&State>,
        exc: Option<&State>,
        depth: usize,
    ) -> Option<()> {
        if depth >= MAX_DEPTH {
            return None;
        }
        self.eat(b'[')?;
        out.push(b'[');
        let mut first = true;
        self.ws();
        if self.peek()? == b']' {
            self.i += 1;
            out.push(b']');
            return Some(());
        }
        loop {
            self.ws();
            if !first {
                out.push(b',');
            }
            first = false;
            match self.peek()? {
                b'{' => self.object(out, inc, exc, depth + 1)?,
                b'[' => self.array(out, inc, exc, depth + 1)?,
                // Kept: the filter keeps or drops a value in an array by its member, and this
                // copy errs towards keeping.
                _ => self.copy(out, depth)?,
            }
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b']' => {
                    self.i += 1;
                    out.push(b']');
                    return Some(());
                }
                _ => return None,
            }
        }
    }

    /// Reads a member name at `self.i` into `self.key`, unescaped.
    fn key_into(&mut self) -> Option<()> {
        self.key.clear();
        if self.peek()? != b'"' {
            return None;
        }
        self.i += 1;
        let start = self.i;
        let end = self.string_end()?;
        let raw = &self.b[start..end - 1];
        if !raw.contains(&b'\\') {
            self.key.extend_from_slice(raw);
            return Some(());
        }
        let text: String = unescape(raw)?;
        self.key.extend_from_slice(text.as_bytes());
        Some(())
    }

    /// From just past an opening quote, moves past the closing one and returns that position.
    fn string_end(&mut self) -> Option<usize> {
        loop {
            let k = memchr::memchr2(b'"', b'\\', self.b.get(self.i..)?)?;
            self.i += k;
            if self.b[self.i] == b'\\' {
                self.i += 2;
            } else {
                self.i += 1;
                return Some(self.i);
            }
        }
    }

    /// Copies the value at `self.i` as it is.
    fn copy(&mut self, out: &mut Vec<u8>, depth: usize) -> Option<()> {
        let start = self.i;
        self.skip(depth)?;
        out.extend_from_slice(&self.b[start..self.i]);
        Some(())
    }

    /// Moves past the value at `self.i`, checking only its structure.
    fn skip(&mut self, depth: usize) -> Option<()> {
        self.ws();
        match self.peek()? {
            b'"' => {
                self.i += 1;
                self.string_end().map(|_| ())
            }
            b'{' | b'[' => {
                let mut stack = Vec::with_capacity(8);
                // The next opening or quote, and the next closing, each searched again only once
                // passed: an array of numbers is two vectorised scans.
                let mut open: Option<usize> = None;
                let mut close: Option<usize> = None;
                loop {
                    let rest = self.b.get(self.i..)?;
                    let o = match open {
                        Some(o) if o >= self.i => Some(o),
                        _ => memchr::memchr3(b'"', b'{', b'[', rest).map(|k| self.i + k),
                    };
                    let c = match close {
                        Some(c) if c >= self.i => c,
                        _ => self.i + memchr::memchr2(b'}', b']', rest)?,
                    };
                    open = o;
                    close = Some(c);
                    self.i = o.map_or(c, |o| o.min(c));
                    match self.b[self.i] {
                        b'"' => {
                            self.i += 1;
                            self.string_end()?;
                        }
                        b @ (b'{' | b'[') => {
                            if depth + stack.len() >= MAX_DEPTH {
                                return None;
                            }
                            stack.push(if b == b'{' { b'}' } else { b']' });
                            self.i += 1;
                        }
                        b => {
                            if stack.pop()? != b {
                                return None;
                            }
                            self.i += 1;
                            if stack.is_empty() {
                                return Some(());
                            }
                        }
                    }
                }
            }
            _ => {
                let start = self.i;
                while let Some(c) = self.peek() {
                    if matches!(c, b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t') {
                        break;
                    }
                    self.i += 1;
                }
                (self.i > start).then_some(())
            }
        }
    }
}

/// A JSON string body's escapes decoded, or None when one is malformed.
fn unescape(raw: &[u8]) -> Option<String> {
    let mut units: Vec<u16> = Vec::with_capacity(raw.len());
    let text = std::str::from_utf8(raw).ok()?;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut buf = [0u16; 2];
            units.extend_from_slice(c.encode_utf16(&mut buf));
            continue;
        }
        let unit = match chars.next()? {
            '"' => u16::from(b'"'),
            '\\' => u16::from(b'\\'),
            '/' => u16::from(b'/'),
            'b' => 8,
            'f' => 12,
            'n' => u16::from(b'\n'),
            'r' => u16::from(b'\r'),
            't' => u16::from(b'\t'),
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                if hex.len() != 4 {
                    return None;
                }
                u16::from_str_radix(&hex, 16).ok()?
            }
            _ => return None,
        };
        units.push(unit);
    }
    // A lone surrogate has no UTF-8 form to match patterns against: keep the source whole.
    String::from_utf16(&units).ok()
}

#[cfg(test)]
mod tests;
