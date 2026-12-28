//! Cold cosine IVF benchmark on Linux x86-64. Example:
//! cargo run --release -p lucene-ivf --example ivf_cold -- PREFIX 0 128 auto_disk:a:a auto:a:a
//! Each case is quantizer:probes:rerank[:calibration_recall]. "a" uses the calibrated setting.
//! auto_disk uses the disk policy. Run on a local filesystem
//! supporting O_DIRECT. Results include single-thread synchronous reads, with
//! no page reuse, read-ahead, artificial delays or storage-wide cache flush.
//! The host or device may still cache reads below the Linux guest.
// ARITH: local benchmark inputs must fit in memory and have valid shapes.
#![allow(clippy::arithmetic_side_effects)]
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn main() {
    eprintln!("ivf_cold requires x86-64 Linux");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn main() {
    bench::run()
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod bench {
    use lucene_ivf::{
        AutoQuantizer, FieldVectors, IvfParams, IvfReader, IvfWriter, Probes, RangeSource, Rerank,
        SearchParams, Similarity, VectorEncoding,
    };
    use lucene_util::quantization::ScalarEncoding;
    use lucene_vector_quant::{
        osq::OsqFactory, pq4::Pq4Factory, rabitq::ExRabitqFactory, QuantizerFactory,
        QuantizerRegistry,
    };
    use std::{
        borrow::Cow,
        fs::{File, OpenOptions},
        io::Write,
        os::unix::fs::{FileExt, OpenOptionsExt},
        sync::{
            atomic::{AtomicUsize, Ordering::Relaxed},
            Arc,
        },
        time::Instant,
    };

    const PAGE: usize = 4096;
    const DIRECT: i32 = 0o40000; // Linux x86-64 O_DIRECT.
    const ID: [u8; 16] = [3; 16];
    const K: usize = 10;

    struct Disk {
        file: File,
        len: usize,
        bytes: AtomicUsize,
    }
    impl Disk {
        fn create(kind: &str, data: &[u8]) -> Arc<Self> {
            let path = std::path::PathBuf::from(
                std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR to a local disk"),
            )
            .join(format!("cold-{}.{kind}", std::process::id()));
            let mut w = File::create_new(&path).unwrap();
            w.write_all(data).unwrap();
            w.set_len(data.len().next_multiple_of(PAGE) as u64).unwrap();
            w.sync_all().unwrap();
            drop(w);
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(DIRECT)
                .open(&path)
                .unwrap();
            std::fs::remove_file(path).unwrap();
            Arc::new(Self {
                file,
                len: data.len(),
                bytes: AtomicUsize::new(0),
            })
        }
    }
    impl RangeSource for Disk {
        fn len(&self) -> usize {
            self.len
        }
        fn read(&self, offset: usize, len: usize) -> lucene_ivf::Result<Cow<'_, [u8]>> {
            assert!(offset <= self.len && len <= self.len - offset);
            let skip = offset % PAGE;
            let bytes = (skip + len).next_multiple_of(PAGE);
            let mut buf = vec![0u8; bytes + PAGE];
            let start = buf.as_ptr().align_offset(PAGE);
            self.file
                .read_exact_at(&mut buf[start..start + bytes], (offset - skip) as u64)
                .unwrap();
            self.bytes.fetch_add(bytes, Relaxed);
            buf.copy_within(start + skip..start + skip + len, 0);
            buf.truncate(len);
            Ok(Cow::Owned(buf))
        }
    }
    fn io_bytes() -> u64 {
        let info = std::fs::read_to_string("/proc/self/io").unwrap();
        info.lines()
            .find_map(|l| l.strip_prefix("read_bytes: "))
            .unwrap()
            .parse()
            .unwrap()
    }
    fn load<T>(path: &str, decode: fn([u8; 4]) -> T) -> (usize, usize, Vec<T>) {
        let b = std::fs::read(path).unwrap();
        let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
        let d = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
        assert_eq!(b.len(), 8 + 4 * n * d);
        (
            n,
            d,
            b[8..]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|v| decode(*v))
                .collect(),
        )
    }
    fn factory(name: &str) -> Box<dyn QuantizerFactory> {
        match name {
            "pq4" => Box::new(Pq4Factory::Balanced),
            "quality" => Box::new(Pq4Factory::Quality),
            "bbq" => Box::new(OsqFactory::bbq()),
            "osq2" => Box::new(OsqFactory::new(ScalarEncoding::DibitQueryNibble)),
            "erq2" | "erq3" | "erq4" => Box::new(ExRabitqFactory::new(name[3..].parse().unwrap())),
            "auto" | "auto_disk" => Box::new(AutoQuantizer::with_defaults()),
            _ => panic!("unknown quantizer {name}"),
        }
    }
    pub fn run() {
        let args: Vec<_> = std::env::args().collect();
        let prefix = &args[1];
        let first: usize = args[2].parse().unwrap();
        let count: usize = args[3].parse().unwrap();
        let (n, dim, base) = load(&format!("{prefix}.base.fbin"), f32::from_le_bytes);
        let (nq, d, qs) = load(&format!("{prefix}.query.fbin"), f32::from_le_bytes);
        let (ng, k, gt) = load(&format!("{prefix}.gt.ibin"), i32::from_le_bytes);
        assert!(dim == d && ng == nq && k >= K && count > 0 && first + count <= nq);
        let docs: Vec<i32> = (0..n as i32).collect();
        let reg = QuantizerRegistry::with_builtins();
        println!("case,mode,query,hits,reranked,clusters,posting_bytes,vector_bytes,us,code_size,postings_len,vectors_len");
        for spec in &args[4..] {
            let opts: Vec<_> = spec.split(':').collect();
            assert!((3..=4).contains(&opts.len()));
            let name = opts[0];
            let mut w = IvfWriter::new(&ID, "");
            w.set_disk_auto(name == "auto_disk");
            w.add_field(
                &FieldVectors {
                    number: 0,
                    similarity: Similarity::Cosine,
                    dimension: dim,
                    docs: &docs,
                    vectors: &base,
                },
                factory(name).as_ref(),
                &IvfParams {
                    rerank_encoding: VectorEncoding::F16,
                    calibration_recall: opts
                        .get(3)
                        .map(|r| r.parse::<f32>().unwrap())
                        .or(IvfParams::default().calibration_recall),
                    ..IvfParams::default()
                },
            )
            .unwrap();
            let files = w.finish();
            let p = Disk::create("ivp", &files.postings);
            let v = Disk::create("ivv", &files.vectors);
            let ram_p = Arc::new(files.postings);
            let ram_v = Arc::new(files.vectors);
            let params = SearchParams {
                k: K,
                nprobe: match opts[1] {
                    "a" => Probes::Auto,
                    s => Probes::Fixed(s.parse().unwrap()),
                },
                rerank: match opts[2] {
                    "a" => Rerank::Auto,
                    s => Rerank::Fixed(s.parse().unwrap()),
                },
            };
            let mut expected = Vec::new();
            for mode in ["warm", "vectors", "both"] {
                let ps: Arc<dyn RangeSource> = if mode == "both" {
                    p.clone()
                } else {
                    ram_p.clone()
                };
                let vs: Arc<dyn RangeSource> = if mode == "warm" {
                    ram_v.clone()
                } else {
                    v.clone()
                };
                let reader = IvfReader::open(&files.meta, ps, vs, &ID, "", &reg).unwrap();
                let field = reader.field(0).unwrap();
                let size = field.quantizer().code_len();
                let before = io_bytes();
                let mut requested = 0;
                for i in first..first + count {
                    p.bytes.store(0, Relaxed);
                    v.bytes.store(0, Relaxed);
                    let start = Instant::now();
                    let out = reader
                        .search_with(0, &qs[i * dim..(i + 1) * dim], &params, None, None)
                        .unwrap();
                    let elapsed = start.elapsed().as_micros();
                    let pb = p.bytes.load(Relaxed);
                    let vb = v.bytes.load(Relaxed);
                    requested += pb + vb;
                    let ids: Vec<_> = out.hits.iter().map(|h| h.doc).collect();
                    if mode == "warm" {
                        expected.push(ids.clone());
                    } else {
                        assert_eq!(ids, expected[i - first]);
                    }
                    let hits = ids
                        .iter()
                        .filter(|doc| gt[i * k..i * k + K].contains(doc))
                        .count();
                    println!(
                        "{spec},{mode},{i},{hits},{},{},{pb},{vb},{elapsed},{size},{},{}",
                        out.stats.reranked,
                        out.stats.clusters_scanned,
                        p.len(),
                        v.len()
                    );
                }
                let actual = io_bytes() - before;
                eprintln!(
                    "{spec} {mode} {} {size}B aligned={requested} kernel={actual}",
                    field.quantizer().name()
                );
                if mode != "warm" {
                    assert!(
                        requested > 0 && actual >= requested as u64,
                        "direct reads not confirmed"
                    );
                }
            }
        }
    }
}
