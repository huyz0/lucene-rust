//! Lucene analysis for the JVM plugin: an analyzer described by the Java side
//! (its char filters, tokenizer and token filters, by their SPI names and
//! factory arguments, recovered from the Lucene objects OpenSearch built) is
//! built here with `lucene_analysis::factory::CustomAnalyzer` and run over a
//! field's text.
//!
//! The Java side (`AnalyzerSpec`) writes the spec; this module builds each
//! distinct spec once and keeps it, so a spec is a cache key, not a handle
//! with a lifecycle. Java never sends a spec it could not describe exactly,
//! and checks every new spec against its own analyzer on a probe text before
//! trusting it.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, RwLock};

use lucene_analysis::factory::{CustomAnalyzer, FactoryError, JavaArgs, ResourceLoader};
use lucene_analysis::TokenStream;

use crate::query_blob::Cursor;
use crate::status::{set_last_error, Status};

/// The spec layout's version byte.
pub const SPEC_VERSION: u8 = 1;

/// At most this many distinct specs are kept; one more clears the cache
/// (an index with this many analyzers is not a steady state worth tuning).
const MAX_SPECS: usize = 4096;

static ANALYZERS: LazyLock<RwLock<HashMap<Vec<u8>, Arc<CustomAnalyzer>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// One component: its SPI name and factory arguments.
struct Component {
    name: String,
    args: JavaArgs,
}

/// The resources a spec carries inline (word lists, mapping rules), served
/// to the factories by name.
struct InlineLoader(HashMap<String, Vec<u8>>);

impl ResourceLoader for InlineLoader {
    fn open_resource(&self, resource: &str) -> Result<Vec<u8>, FactoryError> {
        self.0
            .get(resource)
            .cloned()
            .ok_or_else(|| FactoryError::io(format!("Resource not found: {resource}")))
    }
}

fn invalid(message: String) -> Status {
    set_last_error(message);
    Status::InvalidArgument
}

fn utf8<'a>(b: &'a [u8], what: &str) -> Result<&'a str, Status> {
    std::str::from_utf8(b).map_err(|_| invalid(format!("analysis spec: {what} is not UTF-8")))
}

fn component(c: &mut Cursor<'_>) -> Result<Component, Status> {
    let name = utf8(c.bytes()?, "a component name")?.to_string();
    let n = c.length()?;
    let mut args = JavaArgs::new();
    for _ in 0..n {
        let k = utf8(c.bytes()?, "an argument name")?;
        let v = utf8(c.bytes()?, "an argument value")?;
        args.put(k, v);
    }
    Ok(Component { name, args })
}

/// Builds the analyzer a spec describes.
///
/// | field | layout |
/// |---|---|
/// | version | `u8`, [`SPEC_VERSION`] |
/// | gaps | `position_increment_gap: i32`, `offset_gap: i32` |
/// | char filters | `n: i32`, then `n` components |
/// | tokenizer | one component |
/// | token filters | `n: i32`, then `n` components |
/// | resources | `n: i32`, then `n` of `name: bytes`, `content: bytes` |
///
/// A component is `name: bytes`, `n: i32`, then `n` of `key: bytes`,
/// `value: bytes`. Trailing bytes are an error.
fn build(spec: &[u8]) -> Result<CustomAnalyzer, Status> {
    // The analysis modules' factories, and the `thai` tokenizer's word
    // iterator (ICU's Thai dictionary).
    crate::analysis_modules::register();
    let mut c = Cursor::new(spec);
    let version = c.u8()?;
    if version != SPEC_VERSION {
        return Err(invalid(format!(
            "analysis spec version {version}, expected {SPEC_VERSION}"
        )));
    }
    let pos_gap = c.i32()?;
    let offset_gap = c.i32()?;
    let mut char_filters = Vec::new();
    for _ in 0..c.length()? {
        char_filters.push(component(&mut c)?);
    }
    let tokenizer = component(&mut c)?;
    let mut filters = Vec::new();
    for _ in 0..c.length()? {
        filters.push(component(&mut c)?);
    }
    let mut resources = HashMap::new();
    for _ in 0..c.length()? {
        let name = utf8(c.bytes()?, "a resource name")?.to_string();
        resources.insert(name, c.bytes()?.to_vec());
    }
    if c.pos() != spec.len() {
        return Err(invalid(format!(
            "analysis spec: {} trailing bytes",
            spec.len().saturating_sub(c.pos())
        )));
    }
    let factory = |e: FactoryError| invalid(format!("analysis spec: {e}"));
    let mut b = CustomAnalyzer::builder_with_loader(Box::new(InlineLoader(resources)))
        .with_position_increment_gap(pos_gap)
        .map_err(factory)?
        .with_offset_gap(offset_gap)
        .map_err(factory)?;
    for cf in char_filters {
        b = b.add_char_filter_args(&cf.name, cf.args).map_err(factory)?;
    }
    b = b
        .with_tokenizer_args(&tokenizer.name, tokenizer.args)
        .map_err(factory)?;
    for f in filters {
        b = b.add_token_filter_args(&f.name, f.args).map_err(factory)?;
    }
    b.build().map_err(factory)
}

/// The analyzer for `spec`, built on its first use.
pub fn analyzer(spec: &[u8]) -> Result<Arc<CustomAnalyzer>, Status> {
    if let Some(a) = ANALYZERS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(spec)
    {
        return Ok(Arc::clone(a));
    }
    let built = Arc::new(build(spec)?);
    let mut map = ANALYZERS.write().unwrap_or_else(|e| e.into_inner());
    if map.len() >= MAX_SPECS {
        map.clear();
    }
    Ok(Arc::clone(map.entry(spec.to_vec()).or_insert(built)))
}

/// An analyzer registered for indexing: its spec's analyzer, and the
/// similarity's `toString()` for the one error that names it.
pub struct Registered {
    pub analyzer: Arc<CustomAnalyzer>,
    pub similarity: String,
}

/// At most this many registrations are kept, for the life of the process (a
/// registration is a field's analyzer, so there are only as many as there
/// are distinct analyzer and similarity pairs).
const MAX_REGISTERED: usize = 1 << 16;

#[derive(Default)]
struct Registry {
    by_key: HashMap<Vec<u8>, u32>,
    entries: Vec<Arc<Registered>>,
}

static REGISTRY: LazyLock<RwLock<Registry>> = LazyLock::new(Default::default);

/// Registers `spec: bytes, similarity: bytes` (UTF-8), once per distinct
/// pair, and answers its id for [`registered`].
pub fn register(blob: &[u8]) -> Result<u32, Status> {
    if let Some(&id) = REGISTRY
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .by_key
        .get(blob)
    {
        return Ok(id);
    }
    let mut c = Cursor::new(blob);
    let spec = c.bytes()?;
    let similarity = utf8(c.bytes()?, "the similarity")?.to_string();
    if c.pos() != blob.len() {
        return Err(invalid("analysis registration: trailing bytes".to_string()));
    }
    let analyzer = analyzer(spec)?;
    let mut r = REGISTRY.write().unwrap_or_else(|e| e.into_inner());
    if let Some(&id) = r.by_key.get(blob) {
        return Ok(id);
    }
    if r.entries.len() >= MAX_REGISTERED {
        return Err(invalid(format!(
            "analysis registration: more than {MAX_REGISTERED} analyzers"
        )));
    }
    let id = u32::try_from(r.entries.len()).map_err(|_| Status::InvalidArgument)?;
    r.entries.push(Arc::new(Registered {
        analyzer,
        similarity,
    }));
    r.by_key.insert(blob.to_vec(), id);
    Ok(id)
}

/// The registration `id` names.
pub fn registered(id: i32) -> Result<Arc<Registered>, Status> {
    let r = REGISTRY.read().unwrap_or_else(|e| e.into_inner());
    usize::try_from(id)
        .ok()
        .and_then(|i| r.entries.get(i))
        .cloned()
        .ok_or_else(|| invalid(format!("no analyzer registered as {id}")))
}

fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    // A term is at most 32766 bytes in an index, but analysis itself has no
    // such limit; a length past i32 cannot come from a Java string.
    put_i32(out, i32::try_from(b.len()).unwrap_or(i32::MAX));
    out.extend_from_slice(b);
}

/// Runs `spec`'s analyzer over `text` as field `field`, the way a consumer
/// drains a stream (`reset`, every `incrementToken`, `end`, `close`).
///
/// The result is `count: i32`, then per token: `term: bytes`,
/// `position_increment: i32`, `position_length: i32`, `start_offset: i32`,
/// `end_offset: i32`, `type: bytes`, `flags: i32`, `keyword: u8`,
/// `term_frequency: i32`, `payload: i32` length (-1 for none) and its bytes;
/// then what `end()` left: `end_offset: i32`, `position_increment: i32`.
/// Offsets count UTF-16 units, as Java's do.
pub fn analyze(spec: &[u8], field: &str, text: &str) -> Result<Vec<u8>, Status> {
    let analyzer = analyzer(spec)?;
    let failed = |e: lucene_analysis::AnalysisError| invalid(format!("analysis: {e}"));
    let mut stream = analyzer
        .analyzer()
        .token_stream(field, text)
        .map_err(failed)?;
    let mut out = Vec::with_capacity(text.len().saturating_mul(3).saturating_add(16)); // alloc-ok: sized from a &str Rust already holds
    put_i32(&mut out, 0);
    let mut count: i32 = 0;
    stream.reset().map_err(failed)?;
    while stream.increment_token().map_err(failed)? {
        let a = stream.attributes();
        put_bytes(&mut out, a.term_bytes());
        put_i32(&mut out, a.position_increment());
        put_i32(&mut out, a.position_length());
        put_i32(&mut out, a.start_offset());
        put_i32(&mut out, a.end_offset());
        put_bytes(&mut out, a.token_type().as_bytes());
        put_i32(&mut out, a.flags());
        out.push(u8::from(a.is_keyword()));
        put_i32(&mut out, a.term_frequency());
        match a.payload() {
            Some(p) => put_bytes(&mut out, p),
            None => put_i32(&mut out, -1),
        }
        count = count.saturating_add(1);
    }
    stream.end().map_err(failed)?;
    let a = stream.attributes();
    put_i32(&mut out, a.end_offset());
    put_i32(&mut out, a.position_increment());
    stream.close().map_err(failed)?;
    out[..4].copy_from_slice(&count.to_le_bytes());
    Ok(out)
}

/// Encoders for the layouts [`build`] reads, for tests that drive the entry
/// points.
#[cfg(any(test, feature = "test-support"))]
pub mod test_support {
    use super::*;

    /// A spec in [`build`]'s layout.
    pub fn spec(
        char_filters: &[(&str, &[(&str, &str)])],
        tokenizer: (&str, &[(&str, &str)]),
        filters: &[(&str, &[(&str, &str)])],
        resources: &[(&str, &str)],
    ) -> Vec<u8> {
        fn comp(out: &mut Vec<u8>, (name, args): (&str, &[(&str, &str)])) {
            put_bytes(out, name.as_bytes());
            put_i32(out, args.len() as i32);
            for (k, v) in args {
                put_bytes(out, k.as_bytes());
                put_bytes(out, v.as_bytes());
            }
        }
        let mut out = vec![SPEC_VERSION];
        put_i32(&mut out, 100);
        put_i32(&mut out, 1);
        put_i32(&mut out, char_filters.len() as i32);
        for &c in char_filters {
            comp(&mut out, c);
        }
        comp(&mut out, tokenizer);
        put_i32(&mut out, filters.len() as i32);
        for &f in filters {
            comp(&mut out, f);
        }
        put_i32(&mut out, resources.len() as i32);
        for (n, c) in resources {
            put_bytes(&mut out, n.as_bytes());
            put_bytes(&mut out, c.as_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::spec;
    use super::*;

    /// The terms, increments and offsets of an [`analyze`] result.
    fn tokens(blob: &[u8]) -> (Vec<(String, i32, i32, i32)>, i32) {
        let mut c = Cursor::new(blob);
        let n = c.length().unwrap();
        let mut out = Vec::new();
        for _ in 0..n {
            let term = String::from_utf8(c.bytes().unwrap().to_vec()).unwrap();
            let inc = c.i32().unwrap();
            let _len = c.i32().unwrap();
            let start = c.i32().unwrap();
            let end = c.i32().unwrap();
            c.bytes().unwrap();
            c.i32().unwrap();
            c.u8().unwrap();
            c.i32().unwrap();
            if c.i32().unwrap() >= 0 {
                unreachable!("no payloads here");
            }
            out.push((term, inc, start, end));
        }
        let final_offset = c.i32().unwrap();
        c.i32().unwrap();
        assert_eq!(c.pos(), blob.len());
        (out, final_offset)
    }

    #[test]
    fn a_spec_builds_the_chain_it_names_and_counts_utf16_offsets() {
        let s = spec(
            &[("htmlStrip", &[])],
            ("standard", &[("maxTokenLength", "255")]),
            &[
                ("lowercase", &[]),
                ("stop", &[("words", "w.txt"), ("ignoreCase", "true")]),
            ],
            &[("w.txt", "the\nof\n")],
        );
        let (t, end) = tokens(&analyze(&s, "body", "<b>The</b> 😀 Rust of Lucene").unwrap());
        // "😀" is two UTF-16 units; "<b>" and "</b>" are stripped but count.
        assert_eq!(
            t,
            vec![
                ("😀".to_string(), 2, 11, 13),
                ("rust".to_string(), 1, 14, 18),
                ("lucene".to_string(), 2, 22, 28),
            ]
        );
        assert_eq!(end, 28);
        // The same spec is built once.
        let before = analyzer(&s).unwrap();
        analyze(&s, "body", "again").unwrap();
        assert!(Arc::ptr_eq(&before, &analyzer(&s).unwrap()));
    }

    #[test]
    fn registration_uses_the_whole_analyzer_and_similarity_pair() {
        let spec = spec(&[], ("whitespace", &[]), &[], &[]);
        let mut blob = Vec::new();
        put_bytes(&mut blob, &spec);
        put_bytes(&mut blob, b"BM25");
        let id = register(&blob).unwrap();
        assert_eq!(register(&blob).unwrap(), id);
        assert_eq!(registered(id as i32).unwrap().similarity, "BM25");
        blob.push(0);
        assert_eq!(register(&blob), Err(Status::InvalidArgument));
        assert!(crate::status::last_error().contains("trailing bytes"));
        let mut second = Vec::new();
        put_bytes(&mut second, &spec);
        put_bytes(&mut second, b"boolean");
        assert_ne!(register(&second).unwrap(), id);
    }

    /// A spec may name the analysis modules' factories (`analysis_modules`),
    /// whose dictionaries come from a data pack directory: refused while the
    /// pack is in none (unless compiled in), built once it is.
    #[test]
    #[cfg(all(feature = "analysis-kuromoji", feature = "analysis-icu"))]
    fn a_spec_names_an_analysis_module_factory_and_its_data_pack() {
        use lucene_analysis_kuromoji::pack;
        let s = spec(
            &[],
            ("japanese", &[("mode", "search")]),
            &[("icuFolding", &[])],
            &[],
        );
        if pack::RESOURCES.iter().all(|r| r.embedded.is_none()) {
            assert_eq!(
                analyze(&s, "body", "x").unwrap_err(),
                Status::InvalidArgument
            );
            let message = crate::status::last_error();
            assert!(message.contains("data pack kuromoji"), "{message}");
        }
        let dir = lucene_util::test_support::TempDir::new("ffi-data-pack");
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../lucene-analysis-kuromoji/src/resources");
        // The dictionary files are not tracked and only the `embedded-data`
        // build fetches them, so fetch them here when this build did not.
        if pack::RESOURCES.iter().any(|r| !src.join(r.file).exists()) {
            let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/fetch-data.py");
            let status = std::process::Command::new("python3")
                .arg(script)
                .args(["--pack", "kuromoji"])
                .status()
                .unwrap();
            assert!(
                status.success(),
                "scripts/fetch-data.py --pack kuromoji failed"
            );
        }
        std::fs::create_dir_all(dir.path().join(pack::NAME)).unwrap();
        for r in &pack::RESOURCES {
            std::fs::copy(src.join(r.file), dir.path().join(pack::NAME).join(r.file)).unwrap();
        }
        let path = dir.path().to_str().unwrap().as_bytes();
        lucene_analysis::data_pack::add_pack_dir(std::str::from_utf8(path).unwrap());
        let (t, _) = tokens(&analyze(&s, "body", "東京都に住む").unwrap());
        let terms: Vec<_> = t.into_iter().map(|t| t.0).collect();
        assert_eq!(terms, ["東京", "都", "に", "住む"]);
    }

    #[test]
    fn a_bad_spec_is_an_invalid_argument() {
        let s = spec(&[], ("nope", &[]), &[], &[]);
        assert_eq!(analyze(&s, "f", "x").unwrap_err(), Status::InvalidArgument);
        let mut s = spec(&[], ("whitespace", &[]), &[], &[]);
        s.push(0);
        assert_eq!(analyze(&s, "f", "x").unwrap_err(), Status::InvalidArgument);
        let s = spec(
            &[],
            ("whitespace", &[]),
            &[("stop", &[("words", "missing.txt")])],
            &[],
        );
        assert_eq!(analyze(&s, "f", "x").unwrap_err(), Status::InvalidArgument);
    }
}

#[cfg(test)]
mod registry_tests {
    use super::test_support::spec;
    use super::*;

    #[test]
    fn delimited_payload_preserves_utf8_bytes_and_the_next_token_boundary() {
        let spec = spec(
            &[],
            ("whitespace", &[]),
            &[("delimitedPayload", &[("encoder", "identity")])],
            &[],
        );
        let bytes = analyze(&spec, "body", "abc|é def").unwrap();
        let mut c = Cursor::new(&bytes);
        assert_eq!(c.i32().unwrap(), 2);
        for (term, start, end) in [("abc", 0, 5), ("def", 6, 9)] {
            assert_eq!(c.bytes().unwrap(), term.as_bytes());
            assert_eq!(c.i32().unwrap(), 1);
            assert_eq!(c.i32().unwrap(), 1);
            assert_eq!(c.i32().unwrap(), start);
            assert_eq!(c.i32().unwrap(), end);
            c.bytes().unwrap();
            c.i32().unwrap();
            c.u8().unwrap();
            assert_eq!(c.i32().unwrap(), 1);
            if start == 0 {
                assert_eq!(c.bytes().unwrap(), "é".as_bytes());
            } else {
                assert_eq!(c.i32().unwrap(), -1);
            }
        }
        assert_eq!(c.i32().unwrap(), 9);
        c.i32().unwrap();
        assert_eq!(c.remaining(), 0);
    }

    #[test]
    fn full_registry_keeps_existing_ids_after_analyzer_cache_eviction() {
        // Registrations live for the entire process. Filling the registry in
        // this runner would break every subsequent analyzer registration.
        if std::env::var_os("LUCENE_ENGINE_REGISTRY_CHILD").is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact","analysis::registry_tests::full_registry_keeps_existing_ids_after_analyzer_cache_eviction"])
                .env("LUCENE_ENGINE_REGISTRY_CHILD","1")
                .output().unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(
                String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                "{output:?}"
            );
            return;
        }

        let whitespace = spec(&[], ("whitespace", &[]), &[], &[]);
        let pair = |n: usize| {
            let mut blob = Vec::new();
            put_bytes(&mut blob, &whitespace);
            put_bytes(&mut blob, format!("similarity-{n}").as_bytes());
            blob
        };
        let first = register(&pair(0)).unwrap();
        let held = registered(i32::try_from(first).unwrap()).unwrap();
        // Inline resources are part of the cache key, even if unused.
        for i in 0..MAX_SPECS {
            let s = spec(&[], ("whitespace", &[]), &[], &[("unused", &i.to_string())]);
            analyzer(&s).unwrap();
        }
        assert!(!Arc::ptr_eq(
            &held.analyzer,
            &analyzer(&whitespace).unwrap()
        ));
        for i in 1..MAX_REGISTERED {
            register(&pair(i)).unwrap();
        }
        assert_eq!(
            register(&pair(MAX_REGISTERED)),
            Err(Status::InvalidArgument)
        );
        assert_eq!(register(&pair(0)).unwrap(), first);
        assert!(Arc::ptr_eq(
            &held,
            &registered(i32::try_from(first).unwrap()).unwrap()
        ));
    }
}
