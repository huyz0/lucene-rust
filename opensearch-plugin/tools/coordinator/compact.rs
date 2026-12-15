//! Complete-line shortcut for compact ASCII requests. Any miss restarts the
//! streaming decoder from the original bytes. No candidate is executed here.
use super::{plan, Item, Plan};
use lucene_analysis::Analyzer;
use Item::*;

struct Cursor<'a>(&'a [u8]);
impl<'a> Cursor<'a> {
    fn take(&mut self, token: &[u8]) -> bool {
        if let Some(rest) = self.0.strip_prefix(token) {
            self.0 = rest;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, token: &[u8]) -> Option<()> {
        self.take(token).then_some(())
    }
    fn word(&mut self) -> Option<&'a str> {
        self.expect(b"\"")?;
        let end = self
            .0
            .iter()
            .take(257)
            .position(|&b| b == b'"' || b == b'\\' || !(32..128).contains(&b))?;
        if self.0[end] != b'"' {
            return None;
        }
        let value = std::str::from_utf8(&self.0[..end]).ok()?;
        self.0 = &self.0[end + 1..];
        Some(value)
    }
    fn number(&mut self) -> Option<i64> {
        let start = self.0;
        self.take(b"-");
        if !self.take(b"0") {
            while self.0.first().is_some_and(u8::is_ascii_digit) {
                if start.len() - self.0.len() >= 20 {
                    return None;
                }
                self.0 = &self.0[1..];
            }
        }
        std::str::from_utf8(&start[..start.len() - self.0.len()])
            .ok()?
            .parse()
            .ok()
    }

    fn leaf(&mut self, items: &mut Vec<Item>) -> Option<()> {
        if self.take(br#"{"term":{"bucket":"#) {
            let text = self.word()?;
            self.expect(b"}}")?;
            items.extend([
                Open,
                Key("term"),
                Open,
                Key("bucket"),
                Text(text.into()),
                Close,
                Close,
            ]);
        } else {
            self.expect(br#"{"range":{"price":{"#)?;
            items.extend([Open, Key("range"), Open, Key("price"), Open]);
            for i in 0..2 {
                if i == 1 {
                    self.expect(b",")?;
                }
                let op = match self.word()? {
                    "gt" => "gt",
                    "gte" => "gte",
                    "lt" => "lt",
                    "lte" => "lte",
                    _ => return None,
                };
                self.expect(b":")?;
                items.push(Key(op));
                items.push(Num(self.number()?));
            }
            self.expect(b"}}}")?;
            items.extend([Close, Close, Close]);
        }
        Some(())
    }

    fn query(&mut self, items: &mut Vec<Item>) -> Option<()> {
        if self.take(br#"{"match":{"body":"#) {
            let text = self.word()?;
            self.expect(b"}}")?;
            items.extend([
                Open,
                Key("match"),
                Open,
                Key("body"),
                Text(text.into()),
                Close,
                Close,
            ]);
        } else if self.take(br#"{"bool":{"#) {
            items.extend([Open, Key("bool"), Open]);
            for i in 0..4 {
                if i > 0 {
                    self.expect(b",")?;
                }
                let kind = match self.word()? {
                    "must" => "must",
                    "filter" => "filter",
                    "should" => "should",
                    "must_not" => "must_not",
                    _ => return None,
                };
                self.expect(b":[")?;
                items.extend([Key(kind), Array]);
                self.leaf(items)?;
                self.expect(b"]")?;
                items.push(End);
                if self.0.starts_with(b"}") {
                    break;
                }
            }
            self.expect(b"}}")?;
            items.extend([Close, Close]);
        } else {
            self.leaf(items)?;
        }
        Some(())
    }
}

pub(super) fn decode(bytes: &[u8], items: &mut Vec<Item>, analyzer: &Analyzer) -> Option<Plan> {
    let mut c = Cursor(bytes);
    c.expect(b"{")?;
    items.push(Open);
    for i in 0..4 {
        if i > 0 {
            c.expect(b",")?;
        }
        if c.take(br#""query":"#) {
            items.push(Key("query"));
            c.query(items)?;
        } else if c.take(br#""size":"#) {
            items.extend([Key("size"), Num(c.number()?)]);
        } else if c.take(br#""from":"#) {
            items.extend([Key("from"), Num(c.number()?)]);
        } else {
            c.expect(br#""aggs":{"metric":{"#)?;
            let metric = match c.word()? {
                "sum" => "sum",
                "avg" => "avg",
                "stats" => "stats",
                _ => return None,
            };
            c.expect(br#":{"field":"amount"}}}"#)?;
            items.extend([
                Key("aggs"),
                Open,
                Key("metric"),
                Open,
                Key(metric),
                Open,
                Key("field"),
                Text("amount".into()),
                Close,
                Close,
                Close,
            ]);
        }
        if c.take(b"}") {
            items.push(Close);
            if !c.0.is_empty() || items.len() > 96 {
                return None;
            }
            return plan(items, analyzer);
        }
    }
    None
}
