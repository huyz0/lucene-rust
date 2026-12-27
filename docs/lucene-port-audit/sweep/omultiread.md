# Composite iterators and parallel routing

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="omultiread-mr_types"></a>
## Mr types

Translate field numbers via names before forwarding binary and four primitive types.

Missing mapping preserves input number.

**Compared paths** · reader/mod.rs:1397–1416 and SlowCompositeCodecReaderWrapper.java:122–209

**Commits** · `2066cf8ba`

- mod.rs L1397 (`crates/lucene-search/src/reader/mod.rs#L1397`) · M79990, M79991, M79992, M79993, M79994

<a id="omultiread-mr_vectors"></a>
## Mr vectors

Translate each owned vector field in place.

Two metadata searches per field.

**Compared paths** · reader/mod.rs:1420–1434 and ParallelLeafReader.java:328–369

**Commits** · `2066cf8ba`

- mod.rs L1420 (`crates/lucene-search/src/reader/mod.rs#L1420`) · M79995

<a id="omultiread-mr_start"></a>
## Mr start

Store optional streams and bases. Choose last base at or before target.

Exclude maxDoc sentinel.

**Compared paths** · reader/multi_doc_values.rs:43–70 and MultiDocValues.java:607–629 and ReaderUtil.java:48–67

**Commits** · `2066cf8ba`

- multi_doc_values.rs L43 (`crates/lucene-search/src/reader/multi_doc_values.rs#L43`) · M79996, M79997, M79998, M79999

<a id="omultiread-mr_move"></a>
## Mr move

Skip absent or exhausted streams. Translate local IDs. Exact positioning permits equality and updates position on absence.

Advance beyond max exhausts. Exact seek rejects out-of-range.

**Compared paths** · reader/multi_doc_values.rs:74–134,145–157 and MultiDocValues.java:209–295

**Commits** · `2066cf8ba`

- multi_doc_values.rs L74 (`crates/lucene-search/src/reader/multi_doc_values.rs#L74`) · M80000, M80001, M80002, M80003, M80004, M80006

<a id="omultiread-mr_cost"></a>
## Mr cost

Saturating sum of present stream estimates.

Java caches sorted costs and returns zero for lazy numeric.

**Compared paths** · reader/multi_doc_values.rs:136–141 and MultiDocValues.java:304–307,572–574

**Commits** · `2066cf8ba`

- multi_doc_values.rs L136 (`crates/lucene-search/src/reader/multi_doc_values.rs#L136`) · M80005

<a id="omultiread-mr_current"></a>
## Mr current

Delegate numeric, borrowed binary, count and next ordered value.

Requires positioning on a present value.

**Compared paths** · reader/multi_doc_values.rs:161–181 and MultiDocValues.java:300–306,431–440,576–586

**Commits** · `2066cf8ba`

- multi_doc_values.rs L161 (`crates/lucene-search/src/reader/multi_doc_values.rs#L161`) · M80007, M80008, M80009, M80010

<a id="omultiread-mr_open"></a>
## Mr open

Check metadata before norms, numeric and binary. Sorted numeric checks actual streams.

All four open eagerly in Rust. Zero and one leaf bypass.

**Compared paths** · reader/multi_doc_values.rs:184–292 and MultiDocValues.java:47–87,179–225,312–353,450–479

**Commits** · `2066cf8ba`

- multi_doc_values.rs L184 (`crates/lucene-search/src/reader/multi_doc_values.rs#L184`) · M80011, M80012, M80013, M80014, M80015, M80016

<a id="omultiread-mr_cursor"></a>
## Mr cursor

Widen ordinals and stream one owned key per cursor. Restore leaf error after adapter failure.

See EX314 for underlying allocation pattern.

**Compared paths** · reader/multi_doc_values.rs:312–360 and OrdinalMap.java:130–155,268–315

**Commits** · `a7852e477`

- multi_doc_values.rs L312 (`crates/lucene-search/src/reader/multi_doc_values.rs#L312`) · M80017, M80018, M80019

<a id="omultiread-mr_map"></a>
## Mr map

Build global mapping for nonempty multi-leaf sorted and sorted set views.

Missing streams contribute zero keys.

**Compared paths** · reader/multi_doc_values.rs:373–406,466–496 and MultiDocValues.java:594–675

**Commits** · `2066cf8ba`, `a7852e477`

- multi_doc_values.rs L373 (`crates/lucene-search/src/reader/multi_doc_values.rs#L373`) · M80020, M80029

<a id="omultiread-mr_forward"></a>
## Mr forward

Delegate ID, next, advance, cost and exact positioning to shared iterator.

Leaf positions remain local.

**Compared paths** · reader/multi_doc_values.rs:409–426,499–516 and MultiDocValues.java:711–792,851–932

**Commits** · `2066cf8ba`

- multi_doc_values.rs L409 (`crates/lucene-search/src/reader/multi_doc_values.rs#L409`) · M80021, M80022, M80023, M80024, M80025, M80030, M80031, M80032, M80033, M80034

<a id="omultiread-mr_global"></a>
## Mr global

Translate current ordinal using active segment. Resolve bytes through first contributing segment.

Set counts stay local. Invalid global lookup returns error.

**Compared paths** · reader/multi_doc_values.rs:430–452,520–548 and MultiDocValues.java:795–815,935–959

**Commits** · `2066cf8ba`

- multi_doc_values.rs L430 (`crates/lucene-search/src/reader/multi_doc_values.rs#L430`) · M80026, M80027, M80028, M80035, M80036, M80037, M80038

<a id="omultiread-mr_construct"></a>
## Mr construct

Optional stable sort before checked prefix accumulation in i64.

Shared handles replace explicit close policy.

**Compared paths** · reader/multi_reader.rs:35–74 and BaseCompositeReader.java:73–106 and MultiReader.java:74–93

**Commits** · `2066cf8ba`

- multi_reader.rs L35 (`crates/lucene-search/src/reader/multi_reader.rs#L35`) · M80039, M80040, M80041

<a id="omultiread-mr_route"></a>
## Mr route

Validate document and partition real starts.

Direct base retrieval includes terminal start.

**Compared paths** · reader/multi_reader.rs:80–95 and BaseCompositeReader.java:262–277

**Commits** · `2066cf8ba`

- multi_reader.rs L80 (`crates/lucene-search/src/reader/multi_reader.rs#L80`) · M80042, M80043

<a id="omultiread-mr_count"></a>
## Mr count

Cache live total on first use and share cache helper only for sole child.

Rebuild leaf contexts on demand.

**Compared paths** · reader/multi_reader.rs:99–120 and BaseCompositeReader.java:150–168 and MultiReader.java:86–93

**Commits** · `2066cf8ba`, `2fb6707cd`

- multi_reader.rs L99 (`crates/lucene-search/src/reader/multi_reader.rs#L99`) · M80044, M80045, M80046, M80047

<a id="omultiread-mr_children"></a>
## Mr children

Expose immediate borrowed children or recurse into shared leaves in order.

Owned form collects vectors at each level.

**Compared paths** · reader/multi_reader.rs:124–135 and CompositeReaderContext.java:95–131

**Commits** · `2066cf8ba`

- multi_reader.rs L124 (`crates/lucene-search/src/reader/multi_reader.rs#L124`) · M80048, M80049

<a id="omultiread-mr_parallel"></a>
## Mr parallel

Validate maxDoc, known creation majors, nonempty sorts and main reader requirement. First owner supplies term and vector routes.

First owner priority intentional in both.

**Compared paths** · reader/parallel.rs:54–131 and ParallelLeafReader.java:82–193

**Commits** · `2066cf8ba`, `457465b92`, `2fb6707cd`

- parallel.rs L54 (`crates/lucene-search/src/reader/parallel.rs#L54`) · M80050, M80051

<a id="omultiread-mr_owner"></a>
## Mr owner

Expose both reader lists and resolve owner by name. Cache sharing requires identical single main and stored readers.

Arc pointer implements identity.

**Compared paths** · reader/parallel.rs:134–159 and ParallelLeafReader.java:302–325,397–428

**Commits** · `2066cf8ba`

- parallel.rs L134 (`crates/lucene-search/src/reader/parallel.rs#L134`) · M80052, M80053, M80054, M80055

<a id="omultiread-mr_live"></a>
## Mr live

Use first reader visibility and counts, one context at zero and joined fields.

Neither checks identical deletions.

**Compared paths** · reader/parallel.rs:163–178,198–207 and ParallelLeafReader.java:92–122,253–255,315–325

**Commits** · `2066cf8ba`

- parallel.rs L163 (`crates/lucene-search/src/reader/parallel.rs#L163`) · M80056, M80057, M80058, M80059, M80061, M80062

<a id="omultiread-mr_knn"></a>
## Mr knn

Forward target, budget, k and acceptance to owner.

Absent owner yields no hits.

**Compared paths** · reader/parallel.rs:182–196 and ParallelLeafReader.java:468–485

**Commits** · `774c47c43`

- parallel.rs L182 (`crates/lucene-search/src/reader/parallel.rs#L182`) · M80060

<a id="omultiread-mr_values"></a>
## Mr values

Indexed-field routing for terms and first-owner routing for five doc values forms and norms.

No fallback to a later reader.

**Compared paths** · reader/parallel.rs:208–243 and ParallelLeafReader.java:259–262,397–443

**Commits** · `2066cf8ba`

- parallel.rs L208 (`crates/lucene-search/src/reader/parallel.rs#L208`) · M80063, M80064, M80065, M80066, M80067, M80068, M80069

