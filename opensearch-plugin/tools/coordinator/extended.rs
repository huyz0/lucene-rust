//! Bounded search DSL subset for paired local multi-search measurements.
use super::*;
use lucene_aggs::metric_aggs::{
    aggregate_sliced_counting, MetricSpec, ValueKind, NEED_COUNT, NEED_MIN_MAX, NEED_SUM,
};
use lucene_analysis::Analyzer;
use lucene_search::query::{Clause, PointsRangeQuery};
use oss_rest::json::{JsonError, Limits, Token, TokenSink, Tokenizer};
use oss_rest::ndjson::{LineSink, Splitter};
use oss_rest::RestError;
use std::path::Path;
use std::result::Result;

#[derive(Debug)]
struct Invalid;
impl From<JsonError> for Invalid {
    fn from(_: JsonError) -> Self {
        Invalid
    }
}
impl From<RestError> for Invalid {
    fn from(_: RestError) -> Self {
        Invalid
    }
}

#[derive(Debug, PartialEq)]
enum Item {
    Open,
    Close,
    Array,
    End,
    Key(&'static str),
    Text(String),
    Num(i64),
}
use Item::*;

#[derive(Default)]
struct Tokens(Vec<Item>);
impl TokenSink for Tokens {
    type Error = Invalid;
    fn token(&mut self, token: Token<'_>) -> Result<(), Invalid> {
        if self.0.len() >= 96 {
            return Err(Invalid);
        }
        self.0.push(match token {
            Token::StartObject => Open, Token::EndObject => Close,
            Token::StartArray => Array, Token::EndArray => End,
            Token::Key(key) => {
                macro_rules! keys {
                    ($($name:literal),*) => { match key { $($name => Key($name),)* _ => return Err(Invalid) } }
                }
                keys!("query","from","size","term","bucket","bool","must","should","filter","must_not",
                      "range","price","gt","gte","lt","lte","match","body","aggs","metric","stats","avg","sum","field")
            }
            Token::Number(n) => Num(n.parse().map_err(|_| Invalid)?),
            Token::Str{text,last:true} => Text(text.into()),
            _ => return Err(Invalid),
        });
        Ok(())
    }
}

#[path = "compact.rs"]
mod compact;

#[derive(Debug, PartialEq)]
struct Plan {
    query: BooleanQuery,
    from: usize,
    size: usize,
    metric: Option<&'static str>,
}

fn leaf(items: &[Item]) -> Option<(Clause, &[Item])> {
    match items {
        [Open, Key("term"), Open, Key("bucket"), Text(value), Close, Close, rest @ ..] => {
            Some((TermQuery::new("bucket", value.as_bytes()).into(), rest))
        }
        [Open, Key("range"), Open, Key("price"), Open, rest @ ..] => {
            let (mut lo, mut hi) = (None, None);
            let mut tail = rest;
            while let [Key(op), Num(n), next @ ..] = tail {
                match *op {
                    "gte" if lo.is_none() => lo = Some(*n),
                    "gt" if lo.is_none() => lo = Some(n.checked_add(1)?),
                    "lte" if hi.is_none() => hi = Some(*n),
                    "lt" if hi.is_none() => hi = Some(n.checked_sub(1)?),
                    _ => return None,
                }
                tail = next;
            }
            let [Close, Close, Close, rest @ ..] = tail else {
                return None;
            };
            let (lo, hi) = (lo?, hi?);
            (lo <= hi).then(|| (PointsRangeQuery::new("price", lo, hi).into(), rest))
        }
        _ => None,
    }
}

fn query<'a>(items: &'a [Item], analyzer: &Analyzer) -> Option<(BooleanQuery, &'a [Item])> {
    let mut q = BooleanQuery::default();
    match items {
        [Open, Key("match"), Open, Key("body"), Text(text), Close, Close, rest @ ..] => {
            analyzer
                .try_for_each_token(text, |term, _, _, _| {
                    q.should.push(TermQuery::new("body", term).into());
                })
                .ok()?;
            (!q.should.is_empty()).then_some((q, rest))
        }
        [Open, Key("bool"), Open, tail @ ..] => {
            let mut input = tail;
            while let [Key(kind), Array, rest @ ..] = input {
                let dest = match *kind {
                    "must" => &mut q.must,
                    "filter" => &mut q.filter,
                    "must_not" => &mut q.must_not,
                    "should" => &mut q.should,
                    _ => return None,
                };
                if !dest.is_empty() {
                    return None;
                }
                input = rest;
                while let Some((clause, rest)) = leaf(input) {
                    dest.push(clause);
                    input = rest;
                }
                if dest.is_empty() {
                    return None;
                }
                input = input.strip_prefix(&[End])?;
            }
            if q.must.is_empty() && q.filter.is_empty() && q.should.is_empty() {
                return None;
            }
            Some((q, input.strip_prefix(&[Close, Close])?))
        }
        _ => {
            let (clause, rest) = leaf(items)?;
            q.must.push(clause);
            Some((q, rest))
        }
    }
}

fn plan(items: &[Item], analyzer: &Analyzer) -> Option<Plan> {
    let (mut q, mut from, mut size, mut metric) = (None, None, None, None);
    let mut input = items.strip_prefix(&[Open])?;
    while input != [Close] {
        input = match input {
            [Key("query"), rest @ ..] if q.is_none() => {
                let (parsed, rest) = query(rest, analyzer)?;
                q = Some(parsed);
                rest
            }
            [Key("from"), Num(n), rest @ ..] if from.is_none() => {
                from = Some(usize::try_from(*n).ok()?);
                rest
            }
            [Key("size"), Num(n), rest @ ..] if size.is_none() => {
                size = Some(usize::try_from(*n).ok()?);
                rest
            }
            [Key("aggs"), Open, Key("metric"), Open, Key(op), Open, Key("field"), Text(field), Close, Close, Close, rest @ ..]
                if metric.is_none()
                    && field == "amount"
                    && matches!(*op, "stats" | "avg" | "sum") =>
            {
                metric = Some(*op);
                rest
            }
            _ => return None,
        }
    }
    let (from, size) = (from.unwrap_or(0), size.unwrap_or(10));
    if size > 100
        || from > 107 - size
        || metric.is_some() != (size == 0)
        || (size == 0 && from != 0)
    {
        return None;
    }
    Some(Plan {
        query: q?,
        from,
        size,
        metric,
    })
}

// A line may span any number of chunks. Only its bounded decoded tokens survive a feed.
struct Decoder {
    analyzer: Analyzer,
    lexer: Tokenizer,
    tokens: Tokens,
}
impl Decoder {
    fn new() -> Self {
        Self {
            analyzer: Analyzer::standard(None),
            lexer: Tokenizer::new(Limits {
                max_depth: 10,
                max_key_bytes: 32,
                max_number_bytes: 20,
                max_string_bytes: 256,
                string_chunk: 512,
            }),
            tokens: Tokens::default(),
        }
    }
    fn batch(&mut self, input: &[u8], chunk: usize, emit: impl FnMut(Plan)) -> Result<(), Invalid> {
        self.lexer.reset();
        self.tokens.0.clear();
        let mut lines = Lines {
            decoder: self,
            emit,
            contiguous: chunk >= input.len(),
            body: false,
            ready: None,
        };
        let mut split = Splitter::new();
        for part in input.chunks(chunk) {
            split.feed(part, &mut lines)?;
        }
        split.finish()?;
        if split.line() == 1 || split.line().is_multiple_of(2) {
            return Err(Invalid);
        }
        Ok(())
    }
}
struct Lines<'a, F> {
    decoder: &'a mut Decoder,
    emit: F,
    contiguous: bool,
    body: bool,
    ready: Option<Plan>,
}
impl<F: FnMut(Plan)> LineSink for Lines<'_, F> {
    type Error = Invalid;
    fn part(&mut self, bytes: &[u8]) -> Result<(), Invalid> {
        if self.contiguous && self.body {
            if self.ready.is_some() {
                return Err(Invalid);
            }
            let d = &mut self.decoder;
            self.ready = compact::decode(bytes, &mut d.tokens.0, &d.analyzer);
            d.tokens.0.clear();
            if self.ready.is_some() {
                return Ok(());
            }
        }
        self.decoder.lexer.feed(bytes, &mut self.decoder.tokens)
    }
    fn end_line(&mut self, line: u64) -> Result<(), Invalid> {
        let d = &mut self.decoder;
        if let Some(request) = self.ready.take() {
            (self.emit)(request);
        } else {
            d.lexer.finish(&mut d.tokens)?;
            if line.is_multiple_of(2) {
                (self.emit)(plan(&d.tokens.0, &d.analyzer).ok_or(Invalid)?);
            } else if d.tokens.0 != [Open, Close] {
                return Err(Invalid);
            }
        }
        self.body = !self.body;
        d.lexer.reset();
        d.tokens.0.clear();
        Ok(())
    }
}

fn execute(
    readers: &[DirectoryReader],
    engines: &[IndexSearcher<'_, '_>],
    p: Plan,
    out: &mut impl Write,
) {
    let Some(op) = p.metric else {
        search_to(readers, engines, &p.query, p.from, p.size, out);
        return;
    };
    let specs = [MetricSpec {
        field: "amount".into(),
        kind: ValueKind::Long,
        source: Default::default(),
        needs: NEED_COUNT | NEED_SUM | if op == "stats" { NEED_MIN_MAX } else { 0 },
    }];
    let slices = [vec![0]];
    let (mut total, mut count, mut sum, mut min, mut max) =
        (0_u64, 0_u64, 0.0, f64::INFINITY, f64::NEG_INFINITY);
    for (reader, s) in readers.iter().zip(engines) {
        let (states, counts) = aggregate_sliced_counting(
            s.segments(),
            reader.segment_readers(),
            &p.query,
            &specs,
            &[],
            &[],
            &slices,
            None,
        )
        .unwrap();
        total += counts[0].expect("one segment visited");
        let state = states[0].0[0];
        count += state.count;
        sum += state.sum;
        min = min.min(state.min);
        max = max.max(state.max);
    }
    write!(
        out,
        "{{\"total\":{total},\"hits\":[],\"aggregations\":{{\"metric\":{{"
    )
    .unwrap();
    match op {
        "sum" => write!(out, "\"value\":{sum}"),
        "avg" if count == 0 => out.write_all(b"\"value\":null"),
        "avg" => write!(out, "\"value\":{}", sum / count as f64),
        _ if count == 0 => out.write_all(br#""count":0,"sum":0,"min":null,"max":null,"avg":null"#),
        _ => write!(
            out,
            "\"count\":{count},\"sum\":{sum},\"min\":{min},\"max\":{max},\"avg\":{}",
            sum / count as f64
        ),
    }
    .unwrap();
    out.write_all(b"}}}").unwrap();
    out.flush().unwrap();
}

pub(super) fn run(root: &Path, readers: &[DirectoryReader], engines: &[IndexSearcher<'_, '_>]) {
    let mut decoder = Decoder::new();
    let mut out = BufWriter::with_capacity(8192, Drain);
    for shape in ["bool", "range", "match", "stats", "avg", "sum"] {
        let bytes = std::fs::read(root.join(format!("{shape}.ndjson"))).unwrap();
        let check = std::fs::read(root.join(format!("{shape}-check.ndjson"))).unwrap();
        let mut baseline = Vec::new();
        decoder.batch(&check, 1, |p| baseline.push(p)).unwrap();
        let fast: Vec<_> = std::str::from_utf8(&check)
            .unwrap()
            .lines()
            .skip(1)
            .step_by(2)
            .map(|body| {
                compact::decode(body.as_bytes(), &mut Vec::new(), &decoder.analyzer)
                    .expect("benchmark request missed compact decoder")
            })
            .collect();
        assert_eq!(fast, baseline);
        assert_eq!(fast.len(), 9);
        for _ in 0..384 {
            decoder
                .batch(&bytes, bytes.len(), |p| {
                    execute(&readers[..1], &engines[..1], p, &mut out)
                })
                .unwrap();
        }
        for n in [1, 8, 64] {
            let mut file = BufWriter::new(
                std::fs::File::create(root.join(format!("rust-{shape}-{n}.json"))).unwrap(),
            );
            let mut reference = Vec::new();
            decoder.batch(&check, 13, |p| reference.push(p)).unwrap();
            let mut expected = reference.into_iter();
            decoder
                .batch(&check, check.len(), |p| {
                    assert_eq!(expected.next().as_ref(), Some(&p));
                    execute(&readers[..n], &engines[..n], p, &mut file);
                    writeln!(file).unwrap();
                })
                .unwrap();
            assert!(expected.next().is_none());
            file.flush().unwrap();
            for phase in ["stream", "parse", "chunked"] {
                if n != 1 && phase != "stream" {
                    continue;
                }
                let repeats = if phase != "stream" { 128 } else { 2 };
                let chunk = if phase == "chunked" { 64 } else { bytes.len() };
                let mut sample = || {
                    decoder
                        .batch(&bytes, chunk, |p| {
                            if phase != "stream" {
                                black_box(p);
                            } else {
                                execute(&readers[..n], &engines[..n], p, &mut out);
                            }
                        })
                        .unwrap()
                };
                for _ in 0..16 {
                    sample();
                }
                for _ in 0..15 {
                    let start = Instant::now();
                    for _ in 0..repeats {
                        sample();
                    }
                    println!(
                        "{phase} {shape} {n} {}",
                        start.elapsed().as_nanos() / (8 * repeats)
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        let mut d = Decoder::new();
        let data="{}\r\n{\"query\":{\"match\":{\"body\":\"Café CITY1\"}}}\r\n{}\n{\"query\":{\"range\":{\"price\":{\"gt\":-2,\"lt\":2}}}}\n";
        for width in 1..=data.len() {
            let mut plans = Vec::new();
            d.batch(data.as_bytes(), width, |p| plans.push(p)).unwrap();
            assert_eq!(plans.len(), 2);
            assert_eq!(
                plans[0].query.should[0],
                TermQuery::new("body", "café").into()
            );
            assert_eq!(
                plans[1].query.must[0],
                PointsRangeQuery::new("price", -1, 1).into()
            );
        }
        // A normal pretty-printed search uses a tokenizer without the line splitter.
        d.lexer
            .feed(
                b"{\n \"query\":\n {\"term\":{\"bucket\":\"1\"}}\n}",
                &mut d.tokens,
            )
            .unwrap();
        d.lexer.finish(&mut d.tokens).unwrap();
        assert!(plan(&d.tokens.0, &d.analyzer).is_some());
    }
    #[test]
    fn refuse_partial_or_ambiguous_requests() {
        let mut d = Decoder::new();
        for body in [
            "{}\n","{}\n{}","{}\n{}\n","{\"index\":\"other\"}\n{}\n",
            "{}\n{\"query\":{\"range\":{\"price\":{\"gt\":9223372036854775807,\"lt\":1}}}}\n",
            "{}\n{\"query\":{\"bool\":{\"must\":[{\"term\":{\"bucket\":\"0\"}}],\"unknown\":[]}}}\n",
            "{}\n{\"query\":{\"term\":{\"bucket\":\"2\"}},\"size\":0,\"size\":1}\n",
            "{}\n{\"query\":{\"term\":{\"bucket\":\"2\"}}}",
        ] {
            for width in [1,body.len()] {
                assert!(d.batch(body.as_bytes(),width,|_|panic!("unexpected plan")).is_err());
            }
        }
    }

    #[test]
    fn compact_range_agrees_on_single_byte_mutations() {
        let input = br#"{"query":{"range":{"price":{"gt":-10,"lte":30}}},"size":10}"#;
        let mut decoder = Decoder::new();
        for i in 0..input.len() {
            let mut body = *input;
            for b in 0..=255 {
                body[i] = b;
                if let Some(fast) = compact::decode(&body, &mut Vec::new(), &decoder.analyzer) {
                    decoder.lexer.reset();
                    decoder.tokens.0.clear();
                    decoder.lexer.feed(&body, &mut decoder.tokens).unwrap();
                    decoder.lexer.finish(&mut decoder.tokens).unwrap();
                    assert_eq!(
                        Some(fast),
                        plan(&decoder.tokens.0, &decoder.analyzer),
                        "{body:?}"
                    );
                }
            }
        }
    }
}
