# Composite terms, near spans and NRT refresh

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="omulti-multi_stats"></a>
## Multi stats

Sum doc counts with saturation. Frequencies, offsets and positions require all leaves. Payloads require positions everywhere and one payload-bearing leaf. Compare present byte extrema.

Linear sub-reader reduction for extrema and count. Capabilities precomputed.

**Compared paths** · multi_terms.rs:170–213 and MultiTerms.java:51–66,155–179,226–254

**Commits** · `d9bd921b1`, `2066cf8ba`

- multi_terms.rs L170 (`crates/lucene-search/src/multi_terms.rs#L170`) · M78698, M78699, M78700, M78701, M78702, M78703, M78704

<a id="omulti-multi_union"></a>
## Multi union

Own current terms across cursor calls. Initialize all leaves, advance only current ties then select smallest and collect matching indices. Seek positions every sub and classifies global successor.

Java maintains heap and can skip redundant seeks. Union excludes duplicate keys.

**Compared paths** · multi_terms.rs:224–301 and MultiTermsEnum.java:167–229,244–290

**Commits** · `d9bd921b1`, `2066cf8ba`

- multi_terms.rs L224 (`crates/lucene-search/src/multi_terms.rs#L224`) · M78705, M78706, M78707, M78708, M78709, M78710

<a id="omulti-multi_post"></a>
## Multi post

Sum frequencies on current ties. Drain matching leaves in base order into owned IDs and frequencies with optional occurrence and payload copies. Slow impacts wrapper in both.

Deleted docs included by contract. Ordinary leaf execution separate.

**Compared paths** · multi_terms.rs:304–375 and MultiTermsEnum.java:293–355

**Commits** · `2066cf8ba`

- multi_terms.rs L304 (`crates/lucene-search/src/multi_terms.rs#L304`) · M78711, M78712, M78713, M78714, M78715

<a id="omulti-multi_iter"></a>
## Multi iter

All nine accessors forward to materialized cursor. Base addition happened during drain. Java switches sub-cursors while advancing.

Already paid full decoding on construction.

**Compared paths** · multi_terms.rs:383–412 and MultiPostingsEnum.java:97–170

**Commits** · `2066cf8ba`

- multi_terms.rs L383 (`crates/lucene-search/src/multi_terms.rs#L383`) · M78716, M78717, M78718, M78719, M78720, M78721, M78722, M78723, M78724

<a id="omulti-near_fixtures_test"></a>
## Near fixtures test

Collect ordered and unordered arrangements and derive extent-only projections.

Fixture copies per match.

**Compared paths** · near_spans/tests.rs:9–37 and NearSpansOrdered.java:101–119 and NearSpansUnordered.java:72–92

**Commits** · `536939dfa`, `cf85e49ba`

- tests.rs L9 (`crates/lucene-search/src/near_spans/tests.rs#L9`) · M78725, M78726, M78727, M78728

<a id="omulti-near_budget_test"></a>
## Near budget test

Transposition, overlap, exact gap thresholds, wider children, minimum advance and empty lists.

Distinguish slop from reported width.

**Compared paths** · near_spans/tests.rs:40–125 and NearSpansUnordered.java:72–92

**Commits** · `536939dfa`

- tests.rs L40 (`crates/lucene-search/src/near_spans/tests.rs#L40`) · M78729, M78730, M78731, M78732, M78733, M78734

<a id="omulti-near_running_test"></a>
## Near running test

Assert running maximum and three-way window. Examples with increasing ends also pass if end recomputed.

No shrinking maximum demonstrated.

**Compared paths** · near_spans/tests.rs:128–190 and NearSpansUnordered.java:80–92

**Commits** · `536939dfa`

- tests.rs L128 (`crates/lucene-search/src/near_spans/tests.rs#L128`) · M78735, M78736, M78737

<a id="omulti-near_order_test"></a>
## Near order test

Check earliest second clause, later advancement, exhaustion, rejected gaps, singleton and independent three-way cursors.

Static assertions only.

**Compared paths** · near_spans/tests.rs:193–267 and NearSpansOrdered.java:67–116

**Commits** · `536939dfa`

- tests.rs L193 (`crates/lucene-search/src/near_spans/tests.rs#L193`) · M78738, M78739, M78740, M78741, M78742, M78743

<a id="omulti-near_storage"></a>
## Near storage

Rust stores short work arrays inline and exposes only active prefixes for reads and writes. Larger requests use heap vectors.

Linear space in clause count.

**Compared paths** · near_spans.rs:82–107 and NearSpansUnordered.java:39–48

**Commits** · `f272cb854`

- near_spans.rs L82 (`crates/lucene-search/src/near_spans.rs#L82`) · M78744, M78745, M78746

<a id="omulti-near_order"></a>
## Near order

Specialize pairs and otherwise maintain per-clause cursors, greedily seek past previous end and add gap widths. Exhaustion stops walk, callback can omit width.

Forward consumption plus clause loop per anchor. Rust widens gaps to i64.

**Compared paths** · near_spans.rs:149–230 and NearSpansOrdered.java:67–116

**Commits** · `536939dfa`, `f272cb854`

- near_spans.rs L149 (`crates/lucene-search/src/near_spans.rs#L149`) · M78747, M78748

<a id="omulti-near_unorder"></a>
## Near unorder

Running maximum and total length, advance earliest interval to exhaustion. Pairs compare directly. Larger queues sort indices and shift after partition search.

Tie ordering affects emission. See SPN01 for separate compact pair scorer.

**Compared paths** · near_spans.rs:283–395 and NearSpansUnordered.java:54–107

**Commits** · `536939dfa`, `f272cb854`

- near_spans.rs L283 (`crates/lucene-search/src/near_spans.rs#L283`) · M78749, M78750

<a id="omulti-nrt_fixture_test"></a>
## Nrt fixture test

Build ID-only writer, read live stored IDs. Contrast committed and uncommitted snapshots, applied and no-op deletes, retained earlier view, current status and holds.

Exercises Rust flag behavior.

**Compared paths** · nrt_reader/tests.rs:17–126 and StandardDirectoryReader.java:450–475

**Commits** · `52e9f1d6a`

- tests.rs L17 (`crates/lucene-search/src/nrt_reader/tests.rs#L17`) · M78751, M78752, M78753, M78754

<a id="omulti-nrt_refresh_test"></a>
## Nrt refresh test

Check pre-merge pinned files survive, fresh leaves shrink and release follows drop. Stable descending size view rebuilds doc bases and retains pin.

One writer per fixture.

**Compared paths** · nrt_reader/tests.rs:132–213 and StandardDirectoryReader.java:56–60,450–475

**Commits** · `52e9f1d6a`, `8bb180e53`

- tests.rs L132 (`crates/lucene-search/src/nrt_reader/tests.rs#L132`) · M78755, M78756

<a id="omulti-nrt_open"></a>
## Nrt open

Writer provides pinned live infos. Default apply true and write false. Refresh checks currency then version before reopening shared segments. Writer resolves deletes during flush.

Snapshot versions scoped to writer. Java checks writer identity first.

**Compared paths** · nrt_reader.rs:28–80 and IndexWriter.java:509–514,581–591 and StandardDirectoryReader.java:450–475

**Commits** · `52e9f1d6a`

- nrt_reader.rs L28 (`crates/lucene-search/src/nrt_reader.rs#L28`) · M78757, M78758, M78759, M78760, M78761

<a id="omulti-nrt_view"></a>
## Nrt view

Stable permutation applied to reader, with_segment_order rebases shared leaves and clones pin. Presence of hold marks NRT and setter transfers ownership.

Comparator applies to this returned view. Pin release deferred to writer maintenance.

**Compared paths** · nrt_reader.rs:90–116 and StandardDirectoryReader.java:56–60

**Commits** · `8bb180e53`, `52e9f1d6a`

- nrt_reader.rs L90 (`crates/lucene-search/src/nrt_reader.rs#L90`) · M78762, M78763, M78764, M78765

<a id="omulti-ord_reuse_test"></a>
## Ord reuse test

Build sorted byte cursors. Compare retained maps with fresh builds after addition, reordering and removal. Check larger-source preference, tied sharing, unrepresentable remaps and exact retained-byte threshold.

Reuse extension tested on small vocabularies.

**Compared paths** · ordinal_map/tests.rs:4–85 and OrdinalMap.java:412–418

**Commits** · `7b249a977`, `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/ordinal_map/tests.rs#L4`) · M78766, M78767, M78768

<a id="omulti-ord_cost_test"></a>
## Ord cost test

Check dense payload estimate, global held lower bound and shared accounting on clone.

Excludes structural overhead.

**Compared paths** · ordinal_map/tests.rs:91–102 and OrdinalMap.java:397–428

**Commits** · `886b61bd4`

- tests.rs L91 (`crates/lucene-search/src/ordinal_map/tests.rs#L91`) · M78769

<a id="omulti-ord_mapping_test"></a>
## Ord mapping test

Examples assert shared keys, preferred source, empty leaves and reader, and absent ordinals outside bounds.

Rust returns optional values on invalid input.

**Compared paths** · ordinal_map/tests.rs:105–161 and OrdinalMap.java:401–424

**Commits** · `eb76a889c`, `536939dfa`

- tests.rs L105 (`crates/lucene-search/src/ordinal_map/tests.rs#L105`) · M78770, M78771, M78772, M78773, M78774

<a id="omulti-ord_bytes_test"></a>
## Ord bytes test

Verify ordering across segments including multibyte UTF-8 after ASCII. Initialize reusable cursor buffer and disabled failure injection.

Constructor only for streaming fixture.

**Compared paths** · ordinal_map/tests.rs:167–205 and OrdinalMap.java:412–418

**Commits** · `536939dfa`, `cf85e49ba`

- tests.rs L167 (`crates/lucene-search/src/ordinal_map/tests.rs#L167`) · M78775, M78776, M78777

