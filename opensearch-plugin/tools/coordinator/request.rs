//! Streaming decoder for the benchmark's single keyword mapping. Unknown shapes
//! are rejected before execution. Keep the query and token buffers per worker.
use lucene_search::query::{BooleanQuery, Clause, TermQuery};
use oss_rest::json::{JsonError, Limits, Token, TokenSink, Tokenizer};

#[derive(Debug)]
pub enum Error {
    Syntax(JsonError),
    Unsupported,
}

impl From<JsonError> for Error {
    fn from(error: JsonError) -> Self {
        Self::Syntax(error)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(error) => write!(f, "invalid JSON at byte {}", error.offset),
            Self::Unsupported => f.write_str("unsupported request shape"),
        }
    }
}

#[derive(Clone, Copy)]
enum State {
    Start,
    Root,
    From,
    Size,
    Query,
    Term,
    Field,
    Bucket,
    Value,
    CloseTerm,
    CloseQuery,
    Done,
}

struct Sink<'a> {
    state: State,
    from: Option<usize>,
    size: Option<usize>,
    found: bool,
    value: &'a mut Vec<u8>,
}

impl TokenSink for Sink<'_> {
    type Error = Error;

    fn token(&mut self, token: Token<'_>) -> Result<(), Error> {
        use State::*;
        use Token::*;
        self.state = match (self.state, token) {
            (Start, StartObject) => Root,
            (Root, Key("from")) if self.from.is_none() => From,
            (Root, Key("size")) if self.size.is_none() => Size,
            (From, Number(n)) => {
                self.from = Some(n.parse().map_err(|_| Error::Unsupported)?);
                Root
            }
            (Size, Number(n)) => {
                self.size = Some(n.parse().map_err(|_| Error::Unsupported)?);
                Root
            }
            (Root, Key("query")) if !self.found => Query,
            (Query, StartObject) => Term,
            (Term, Key("term")) => Field,
            (Field, StartObject) => Bucket,
            (Bucket, Key("bucket")) => Value,
            (Value, Str { text, last }) => {
                self.value.extend_from_slice(text.as_bytes());
                if last {
                    CloseTerm
                } else {
                    Value
                }
            }
            (CloseTerm, EndObject) => CloseQuery,
            (CloseQuery, EndObject) => {
                self.found = true;
                Root
            }
            (Root, EndObject) if self.found => Done,
            _ => return Err(Error::Unsupported),
        };
        Ok(())
    }
}

pub struct Parser {
    lexer: Tokenizer,
    query: BooleanQuery,
}

// A complete body can borrow the plain keyword until the entire request is
// validated. Anything outside this small grammar goes through the tokenizer.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    #[inline]
    fn skip_space(&mut self) {
        while matches!(self.0.first(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.0 = &self.0[1..];
        }
    }

    #[inline]
    fn take(&mut self, literal: &[u8]) -> Option<()> {
        self.skip_space();
        self.0 = self.0.strip_prefix(literal)?;
        Some(())
    }

    fn number(&mut self) -> Option<usize> {
        self.skip_space();
        let (&first, rest) = self.0.split_first()?;
        if !first.is_ascii_digit() {
            return None;
        }
        self.0 = rest;
        let mut value = usize::from(first - b'0');
        while let Some(&digit) = self.0.first().filter(|b| b.is_ascii_digit()) {
            if first == b'0' || value > 107 {
                return None;
            }
            value = value * 10 + usize::from(digit - b'0');
            self.0 = &self.0[1..];
        }
        Some(value)
    }

    fn keyword(&mut self) -> Option<&'a [u8]> {
        self.take(b"{")?;
        self.take(b"\"term\"")?;
        self.take(b":")?;
        self.take(b"{")?;
        self.take(b"\"bucket\"")?;
        self.take(b":")?;
        self.take(b"\"")?;
        let end = self
            .0
            .iter()
            .take(257)
            .position(|&b| b == b'"' || b == b'\\' || !(32..128).contains(&b))?;
        if self.0[end] != b'"' {
            return None;
        }
        let value = &self.0[..end];
        self.0 = &self.0[end + 1..];
        self.take(b"}")?;
        self.take(b"}")?;
        Some(value)
    }

    fn plain(mut self) -> Option<(&'a [u8], usize, usize)> {
        self.take(b"{")?;
        let (mut value, mut from, mut size) = (None, None, None);
        loop {
            if value.is_none() && self.take(b"\"query\"").is_some() {
                self.take(b":")?;
                value = Some(self.keyword()?);
            } else if from.is_none() && self.take(b"\"from\"").is_some() {
                self.take(b":")?;
                from = Some(self.number()?);
            } else if size.is_none() && self.take(b"\"size\"").is_some() {
                self.take(b":")?;
                size = Some(self.number()?);
            } else {
                return None;
            }
            if self.take(b"}").is_some() {
                break;
            }
            self.take(b",")?;
        }
        self.skip_space();
        let (from, size) = (from.unwrap_or(0), size.unwrap_or(10));
        if !self.0.is_empty() || !(1..=100).contains(&size) || from > 107 - size {
            return None;
        }
        Some((value?, from, size))
    }
}

impl Parser {
    pub fn new() -> Self {
        Self {
            lexer: Tokenizer::new(Limits {
                max_depth: 3,
                max_key_bytes: 32,
                max_string_bytes: 256,
                max_number_bytes: 10,
                string_chunk: 32,
            }),
            query: BooleanQuery {
                must: vec![TermQuery::new("bucket", Vec::with_capacity(256)).into()],
                ..Default::default()
            },
        }
    }

    pub fn complete(&mut self, bytes: &[u8]) -> Result<(&BooleanQuery, usize, usize), Error> {
        let Some((value, from, size)) = Cursor(bytes).plain() else {
            return self.parse([bytes]);
        };
        let Clause::Term(term) = &mut self.query.must[0] else {
            unreachable!()
        };
        term.term.clear();
        term.term.extend_from_slice(value);
        Ok((&self.query, from, size))
    }

    pub fn parse<'a>(
        &mut self,
        chunks: impl IntoIterator<Item = &'a [u8]>,
    ) -> Result<(&BooleanQuery, usize, usize), Error> {
        self.lexer.reset();
        let Clause::Term(term) = &mut self.query.must[0] else {
            unreachable!()
        };
        term.term.clear();
        let mut sink = Sink {
            state: State::Start,
            from: None,
            size: None,
            found: false,
            value: &mut term.term,
        };
        for chunk in chunks {
            self.lexer.feed(chunk, &mut sink)?;
        }
        self.lexer.finish(&mut sink)?;
        let from = sink.from.unwrap_or(0);
        let size = sink.size.unwrap_or(10);
        if !matches!(sink.state, State::Done) || !(1..=100).contains(&size) || from > 107 - size {
            return Err(Error::Unsupported);
        }
        Ok((&self.query, from, size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_complete_to_tokenizer() {
        let mut fast = Parser::new();
        let mut reference = Parser::new();
        let mut compare = |raw: &[u8]| {
            assert_eq!(
                fast.complete(raw).ok(),
                reference.parse(raw.chunks(16)).ok(),
                "{raw:?}"
            );
        };
        let body = br#"{"query":{"term":{"bucket":"hat"}},"size":10,"from":7}"#;
        assert_eq!(Cursor(body).plain(), Some((&b"hat"[..], 7, 10)));
        for i in 0..body.len() {
            compare(&body[..i]);
            let mut input = *body;
            for byte in 0..=255 {
                input[i] = byte;
                compare(&input);
            }
        }
        for term in [
            "",
            "café",
            r"\u0061",
            "a b",
            &"q".repeat(256),
            &"q".repeat(257),
        ] {
            let raw =
                format!(r#" {{ "from" : 1 , "query": {{ "term" : {{ "bucket": "{term}" }} }} }} "#);
            compare(raw.as_bytes());
        }
    }

    #[test]
    fn every_split_and_multi_piece_term() {
        let input = r#"{"size":100,"query":{"term":{"bucket":"café\uD83D\uDE80abcdefghijklmnopqrstuvwxyz0123456789"}},"from":7}"#.as_bytes();
        let mut parser = Parser::new();
        for split in 0..=input.len() {
            let (q, from, size) = parser.parse([&input[..split], &input[split..]]).unwrap();
            assert_eq!((from, size), (7, 100));
            assert_eq!(
                q.must[0],
                TermQuery::new("bucket", "café🚀abcdefghijklmnopqrstuvwxyz0123456789").into()
            );
        }
    }

    #[test]
    fn reject_incomplete_or_unsupported_and_reset() {
        let mut parser = Parser::new();
        let good = r#"{"query":{"term":{"bucket":"1"}}}"#;
        for bad in [
            "".to_string(),
            "{}".into(),
            good.repeat(2),
            good[..good.len() - 1].into(),
            good.replace("bucket", "other"),
            good.replace("1", &"x".repeat(257)),
            good.replace("\"1\"", "false"),
            good.replace("term", "prefix"),
            good.replace("\"query\"", "\"size\":1,\"size\":2,\"query\""),
            good.replace("\"query\"", "\"from\":100,\"query\""),
            good.replace("\"query\"", "\"size\":0,\"query\""),
            good.replace("\"query\"", "\"size\":-1,\"query\""),
            good.replace("\"query\"", "\"timeout\":\"1s\",\"query\""),
        ] {
            assert!(parser.parse(bad.as_bytes().chunks(1)).is_err(), "{bad}");
            let (_, from, size) = parser.parse(good.as_bytes().chunks(1)).unwrap();
            assert_eq!((from, size), (0, 10));
        }
    }
}
