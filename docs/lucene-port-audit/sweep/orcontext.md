# Reader identity, routing and fields

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="orcontext-ctx_vec"></a>
## Ctx vec

Vector size, ordinal and access contracts. Rust returns owned arrays, allowing retention across calls.

Copy work depends on implementation and dimension.

**Compared paths** · reader/mod.rs:708–724 and LeafReader.java:221–243

**Commits** · `2066cf8ba`

- mod.rs L708 (`crates/lucene-search/src/reader/mod.rs#L708`) · M79909, M79910, M79911, M79912, M79913, M79914, M79915

<a id="orcontext-ctx_dyn"></a>
## Ctx dyn

Forward compare, scalar, many, range, bitset, packed and reservation calls.

Unlike the timeout visitor this adapter preserves bulk acceptance.

**Compared paths** · reader/mod.rs:732–752 and PointValues.java:361

**Commits** · `2066cf8ba`

- mod.rs L732 (`crates/lucene-search/src/reader/mod.rs#L732`) · M79916, M79917, M79918, M79919, M79920, M79921, M79922

<a id="orcontext-ctx_key"></a>
## Ctx key

Pointer identity drives equality, hashing and formatting. Default creates fresh state, clones share listeners. Drop drains the mutex once.

Strong keys share listener lifetime. A panic during dispatch can interrupt remaining callbacks.

**Compared paths** · reader/mod.rs:765–866 and IndexReader.java:84–146

**Commits** · `2066cf8ba`

- mod.rs L765 (`crates/lucene-search/src/reader/mod.rs#L765`) · M79923, M79924, M79925, M79926, M79927, M79928, M79929, M79930, M79931, M79932, M79933, M79934

<a id="orcontext-ctx_stats"></a>
## Ctx stats

Max minus live gives deleted count. Seek contributions and sum field statistics across leaves, missing contributes zero.

Saturating sums on Rust side. Flattening adds transient storage proportional to leaves.

**Compared paths** · reader/mod.rs:887–950 and LeafReader.java:81–135 and BaseCompositeReader.java:197–260

**Commits** · `2066cf8ba`

- mod.rs L887 (`crates/lucene-search/src/reader/mod.rs#L887`) · M79935, M79936, M79937, M79938, M79939, M79940, M79941, M79942, M79943, M79944, M79945

<a id="orcontext-ctx_fetch"></a>
## Ctx fetch

Select last base at or below target then reject out-of-range local IDs. Equal bases bypass empty leaves.

Contexts rebuilt before each binary search.

**Compared paths** · reader/mod.rs:952–979 and BaseCompositeReader.java:116–138,171–193

**Commits** · `2066cf8ba`

- mod.rs L952 (`crates/lucene-search/src/reader/mod.rs#L952`) · M79946, M79947, M79948

<a id="orcontext-ctx_meta"></a>
## Ctx meta

Check known creation majors, take minimum version with unknown absorbing, OR block markers, latest for empty.

Rust permits unknown creation major and uses first child for output.

**Compared paths** · reader/mod.rs:991–1049 and ParallelLeafReader.java:127–193

**Commits** · `2066cf8ba`

- mod.rs L991 (`crates/lucene-search/src/reader/mod.rs#L991`) · M79949, M79950, M79951

<a id="orcontext-ctx_leaf"></a>
## Ctx leaf

Unlimited nearest search delegates with maximum visit budget. Optional boxed field APIs and borrowed live bits expose leaf data.

Trait signatures alone cannot establish codec performance.

**Compared paths** · reader/mod.rs:1052–1115 and LeafReader.java:135–450

**Commits** · `2066cf8ba`

- mod.rs L1052 (`crates/lucene-search/src/reader/mod.rs#L1052`) · M79952, M79953, M79954, M79955, M79956, M79957, M79958, M79959, M79960, M79961, M79962, M79963, M79964, M79965, M79966, M79967, M79968, M79969

<a id="orcontext-ctx_seek"></a>
## Ctx seek

Default no skipper or singleton promise, successful integrity default, exact seek before postings, live cardinality or max.

Java requires integrity override. Actual checking and count caching depend on leaf type.

**Compared paths** · reader/mod.rs:1120–1182 and LeafReader.java:145–167,213,443

**Commits** · `2066cf8ba`

- mod.rs L1120 (`crates/lucene-search/src/reader/mod.rs#L1120`) · M79970, M79971, M79973, M79974, M79975

<a id="orcontext-ctx_tree"></a>
## Ctx tree

Dispatch borrowed and shared handles by kind. Depth-first flatten accumulates maxDoc and consecutive ordinals.

Rust constructs a flat vector on demand and saturates bases.

**Compared paths** · reader/mod.rs:1234–1304 and CompositeReaderContext.java:95–131

**Commits** · `2066cf8ba`

- mod.rs L1234 (`crates/lucene-search/src/reader/mod.rs#L1234`) · M79976, M79977, M79978, M79979, M79980, M79981, M79982, M79983

<a id="orcontext-ctx_fields"></a>
## Ctx fields

Retain unused preferred numbers and otherwise allocate from lowest available, then sort numerically.

Duplicate names stop at first entry.

**Compared paths** · reader/mod.rs:1309–1366 and FieldInfos.java:196–217,771–787

**Commits** · `2066cf8ba`

- mod.rs L1309 (`crates/lucene-search/src/reader/mod.rs#L1309`) · M79984, M79985, M79986

<a id="orcontext-ctx_remap"></a>
## Ctx remap

Translate number through source name to destination number for selection and strings.

Unknown mapping preserves the input number.

**Compared paths** · reader/mod.rs:1378–1396 and StoredFieldVisitor.java:40–120

**Commits** · `2066cf8ba`

- mod.rs L1378 (`crates/lucene-search/src/reader/mod.rs#L1378`) · M79987, M79988, M79989

