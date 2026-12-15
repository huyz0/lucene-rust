//! Controlled local response benchmark. No plugin or production request handling.
use super::{search_to, DirectoryReader, Drain, IndexSearcher};
use lucene_search::query::{BooleanQuery, Clause, TermQuery};
use oss_rest::{Length, Response, JSON};
#[cfg(not(feature = "allocations"))]
use std::time::Instant;
use std::{hint::black_box, io::Write, path::Path};

struct Decoder(BooleanQuery);

impl Decoder {
    fn new() -> Self {
        Self(BooleanQuery {
            must: vec![TermQuery::new("bucket", Vec::with_capacity(256)).into()],
            ..Default::default()
        })
    }

    decoder!(decode, borrowing);
    decoder!(vector, vector);
}

macro_rules! decoder {
    ($name:ident, $module:ident) => {
        fn $name(&mut self, bytes: &[u8]) -> Option<(&BooleanQuery, usize, usize)> {
            use oss_rest::$module::{Reader, Token};
            let mut reader = Reader::new(bytes, "wire request");
            reader.start_object("request").ok()?;
            let (mut term, mut size, mut from) = (None, None, None);
            while let Some(key) = reader.next_field().ok()? {
                match key.as_ref() {
                    "query" if term.is_none() => {
                        for name in ["term", "bucket"] {
                            reader.start_object("term query").ok()?;
                            if reader.next_field().ok()?? != name {
                                return None;
                            }
                        }
                        let Token::Str(value) = reader.expect_token().ok()? else {
                            return None;
                        };
                        if value.len() > 256
                            || reader.next_field().ok()?.is_some()
                            || reader.next_field().ok()?.is_some()
                        {
                            return None;
                        }
                        term = Some(value);
                    }
                    "size" | "from" => {
                        let slot = if key == "size" { &mut size } else { &mut from };
                        let Token::Int(n) = reader.expect_token().ok()? else {
                            return None;
                        };
                        if slot.replace(usize::try_from(n).ok()?).is_some() {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
            reader.finish().ok()?;
            let (from, size) = (from.unwrap_or(0), size.unwrap_or(10));
            if !(1..=4096).contains(&size) || from > 4096 - size {
                return None;
            }
            let Clause::Term(q) = &mut self.0.must[0] else {
                unreachable!()
            };
            q.term.clear();
            q.term.extend_from_slice(term?.as_bytes());
            Some((&self.0, from, size))
        }
    };
}
use decoder;

pub(super) fn decode_bench(root: &Path) {
    measure::<false>(root);
    measure::<true>(root);
}

fn measure<const SIMD: bool>(root: &Path) {
    let mut d = Decoder::new();
    for case in ["short", "long", "escaped", "unicode"] {
        let inputs: Vec<_> = (0..8)
            .map(|i| std::fs::read(root.join(format!("{case}-{i}.json"))).unwrap())
            .collect();
        for (i, bytes) in inputs.iter().enumerate() {
            let expected = std::fs::read(root.join(format!("{case}-{i}.txt"))).unwrap();
            let (q, from, size) = if SIMD {
                d.vector(bytes)
            } else {
                d.decode(bytes)
            }
            .unwrap();
            assert_eq!((from, size), (0, 10));
            assert_eq!(q.must[0], TermQuery::new("bucket", expected).into());
        }
        let case = if SIMD {
            format!("simd-{case}")
        } else {
            case.to_owned()
        };
        let mut sample = || {
            for bytes in &inputs {
                let b = black_box(bytes);
                black_box(if SIMD { d.vector(b) } else { d.decode(b) }.unwrap());
            }
        };
        for _ in 0..4000 {
            sample();
        }
        #[cfg(feature = "allocations")]
        {
            let info = allocation_counter::measure(&mut sample);
            println!("memory {case} {}", info.bytes_total / 8);
        }
        #[cfg(not(feature = "allocations"))]
        for _ in 0..21 {
            let start = Instant::now();
            for _ in 0..2048 {
                sample();
            }
            println!("parse {case} {}", start.elapsed().as_nanos() / 16384);
        }
    }
}

pub(super) fn run(root: &Path, readers: &[DirectoryReader], engines: &[IndexSearcher<'_, '_>]) {
    let args: Vec<_> = std::env::args().collect();
    let mode = args[3].as_str();
    let chunked = mode != "buffered";
    let mut decoder = Decoder::new();
    let mut scratch = vec![0u8; super::transport::capacity(mode)];
    for k in [10, 256, 4000] {
        let body = std::fs::read(root.join(format!("wire-{k}.json"))).unwrap();
        let mut sample = |wire: &mut dyn Write| {
            let (query, from, size) = decoder.decode(black_box(&body)).unwrap();
            if scratch.len() > 8192 {
                let mut frame = super::transport::Frame::new(wire, &mut scratch, mode);
                super::serialize(readers, engines, query, from, size, &mut frame);
                frame.finish().unwrap();
                return scratch.len();
            }
            let mut capacity = scratch.len() + if args[3] == "batched" { 32768 } else { 0 };
            let mut resp = Response::new(wire, &mut scratch, false, None, None, None);
            if chunked {
                let mut writer = resp.start(200, Some(JSON), Length::Chunked, &[]).unwrap();
                search_to(readers, engines, query, from, size, &mut writer);
                writer.finish().unwrap();
            } else {
                let mut bytes = Vec::with_capacity(8192);
                search_to(readers, engines, query, from, size, &mut bytes);
                capacity += bytes.capacity();
                resp.send(200, JSON, &bytes).unwrap();
            }
            capacity
        };
        let repeats = match k {
            10 => 64,
            256 => 8,
            _ => 1,
        };
        for _ in 0..(8 * repeats) {
            sample(&mut Drain);
        }
        #[cfg(feature = "allocations")]
        {
            let mut capacity = 0;
            let alloc = allocation_counter::measure(|| capacity = sample(&mut Drain));
            println!("memory {k} {} {capacity}", alloc.bytes_total);
            let mut profiling = Decoder::new();
            let (q, from, size) = profiling.decode(&body).unwrap();
            let search = allocation_counter::measure(|| {
                black_box(super::reduce(engines, q, from, size));
            });
            let page = super::reduce(engines, q, from, size);
            let fetch = allocation_counter::measure(|| {
                let mut runs: Vec<_> = readers
                    .iter()
                    .map(|r| r.segment_readers()[0].stored_run())
                    .collect();
                for hit in &page.score_docs {
                    assert!(runs[hit.shard_index as usize]
                        .visit(hit.doc, &mut super::Source(&mut Drain))
                        .unwrap());
                }
            });
            println!("search {k} {}", search.bytes_total);
            println!("fetch {k} {}", fetch.bytes_total);
            println!("fetch_count {k} {}", fetch.count_total);
        }
        if args.len() > 4 {
            use std::io::Read;
            #[cfg(not(feature = "allocations"))]
            for _ in 0..15 {
                let start = Instant::now();
                for _ in 0..repeats {
                    black_box(sample(&mut Drain));
                }
                println!("encode {k} {}", start.elapsed().as_nanos() / repeats);
            }
            let socket =
                std::net::TcpStream::connect(("127.0.0.1", args[4].parse::<u16>().unwrap()))
                    .unwrap();
            socket.set_nodelay(true).unwrap();
            socket
                .set_read_timeout(Some(std::time::Duration::from_secs(60)))
                .unwrap();
            let mut trigger = [0];
            let mut batch =
                (args[3] == "batched").then(|| std::io::BufWriter::with_capacity(32768, &socket));
            let mut control = &socket;
            loop {
                control.read_exact(&mut trigger).unwrap();
                if trigger[0] == 0 {
                    break;
                }
                let mut send = || {
                    if let Some(out) = batch.as_mut() {
                        sample(out);
                        out.flush().unwrap();
                    } else {
                        sample(&mut control);
                    }
                };
                #[cfg(feature = "allocations")]
                if trigger[0] == 2 {
                    let info = allocation_counter::measure(&mut send);
                    println!("socket_alloc {k} {}", info.bytes_total);
                    continue;
                }
                send();
            }
        }
    }
}

/// One blocking connection per worker, sharing immutable search state.
pub(super) fn concurrent(
    root: &Path,
    readers: &[DirectoryReader],
    engines: &[IndexSearcher<'_, '_>],
) {
    use std::io::{self, Read};
    use std::time::Instant;
    struct Meter(std::net::TcpStream, u128);
    impl Write for Meter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let t = Instant::now();
            let n = self.0.write(bytes);
            self.1 += t.elapsed().as_nanos();
            n
        }
        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }
    let args: Vec<_> = std::env::args().collect();
    let count = args[3].parse::<usize>().unwrap();
    let port = args[4].parse::<u16>().unwrap();
    let body = std::fs::read(root.join("wire-4000.json")).unwrap();
    let body = &body;
    std::thread::scope(|scope| {
        for _ in 0..count {
            scope.spawn(move || {
                let socket = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
                socket.set_nodelay(true).unwrap();
                let mut out = Meter(socket, 0);
                let mut scratch = vec![0; super::transport::capacity("direct")];
                let mut decoder = Decoder::new();
                let mut trigger = [0];
                let mut times = Vec::new();
                loop {
                    out.0.read_exact(&mut trigger).unwrap();
                    if trigger[0] == 0 {
                        break;
                    }
                    out.1 = 0;
                    let (q, from, size) = decoder.decode(body).unwrap();
                    let mut frame = super::transport::Frame::new(&mut out, &mut scratch, "direct");
                    super::serialize(readers, engines, q, from, size, &mut frame);
                    frame.finish().unwrap();
                    if trigger[0] == 2 {
                        times.push(out.1);
                    }
                }
                println!("{times:?}");
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vector_matches_scalar_at_boundaries() {
        let mut a = Decoder::new();
        let mut b = Decoder::new();
        for n in [0, 15, 16, 31, 32, 33, 63, 64, 127, 240] {
            let mut input = br#"{"query":{"term":{"bucket":""#.to_vec();
            let start = input.len();
            input.extend(vec![b'a'; n]);
            input.extend_from_slice(br#""}}}"#);
            for i in start..input.len() {
                let old = input[i];
                for byte in [0, 31, 32, b'"', b'\\', 127, 128, 192, 255] {
                    input[i] = byte;
                    assert_eq!(a.decode(&input), b.vector(&input));
                }
                input[i] = old;
                assert_eq!(a.decode(&input[..i]), b.vector(&input[..i]));
            }
        }
    }
    #[test]
    fn rejects_ambiguous_requests() {
        let mut decoder = Decoder::new();
        for text in [
            r#"{"query":{"term":{"bucket":"0","bucket":"1"}}}"#,
            r#"{"query":{"term":{"bucket":"0"}},"size":1,"size":1}"#,
            r#"{"query":{"term":{"bucket":"0"}},"from":4096}"#,
            r#"{"query":{"term":{"bucket":"0"}}}{}"#,
            r#"{"query":{"term":{"other":"0"}}}"#,
        ] {
            assert!(decoder.decode(text.as_bytes()).is_none());
        }
    }
}
