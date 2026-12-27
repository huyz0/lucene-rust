# Span and interval execution

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="span-iv_scorer"></a>
## Iv scorer

Both cache the last scored document and consume intervals from the already positioned first match. Frequency adds reciprocal max of one and length minus minimum extent plus one, narrowing to float on every addition. Score uses saturation or sigmoid and maximum returns boost.

Linear in intervals consumed on first score. Assumes the two-phase confirmation has positioned the iterator.

**Compared paths** · IntervalScorer.java:36–69,91–94 and IntervalScoreFunction.java:65–74,120–130 ↔ exec/intervals.rs:27–54,79–86 and intervals/iterators.rs:50–59

**Commits** · `e6a886daa`, `80d7887d5`

- intervals.rs L27 (`crates/lucene-search/src/exec/intervals.rs#L27`) · M74805, M74806, M74807, M74815, M74816

<a id="span-iv_approximation"></a>
## Iv approximation

Rust delegates ID, next, advance and cost to the underlying document approximation. Confirmation consumes one interval and rejects the terminal sentinel. Match cost comes from the source, as in Java's two-phase view.

Advance on the raw Rust scorer can stop on an interval-free candidate. Callers must confirm or use an exact iterator.

**Compared paths** · IntervalScorer.java:44–47,71–89 ↔ exec/intervals.rs:58–78

**Commits** · `e6a886daa`

- intervals.rs L58 (`crates/lucene-search/src/exec/intervals.rs#L58`) · M74808, M74809, M74810, M74811, M74812, M74813, M74814

<a id="span-iv_root"></a>
## Iv root

Both derive minimum extent and score function from the query and omit a scorer when the source has no iterator. The Rust sink specializes the scorer over the concrete root iterator, boxing at the scorer interface to reduce dispatch on each step.

Initialization cost depends on the source. Mode is unused here. Inner iterator dispatch depends on the selected source.

**Compared paths** · IntervalQuery.java:121–125,189–197 ↔ exec/intervals.rs:91–113 and intervals/iterators.rs:2220–2255

**Commits** · `e6a886daa`, `80d7887d5`

- intervals.rs L91 (`crates/lucene-search/src/exec/intervals.rs#L91`) · M74817, M74818

<a id="span-iv_explain"></a>
## Iv explain

Rust explicitly advances candidates and confirms until a match or exhaustion. Java advances the two-phase adapter. Only a match on the requested ID gets frequency and the score function's explanation.

Work can include later candidate documents before reporting no match on the requested document.

**Compared paths** · IntervalQuery.java:157–168 ↔ exec/intervals.rs:119–137

**Commits** · `e6a886daa`

- intervals.rs L119 (`crates/lucene-search/src/exec/intervals.rs#L119`) · M74819

<a id="span-iv_fixture_cursor"></a>
## Iv fixture cursor

The scripted iterator uses optional document index, linear next-based advance and per-doc reset of the interval index and boundary pair. It advertises document count, fixed match cost and zero gaps, yielding terminal sentinels beyond available entries.

Test source only. This script assumes interval calls on a valid document and does not model a real postings cursor.

**Compared paths** · IntervalIterator.java:44–96 and IntervalScorer.java:76–89 ↔ exec/intervals.rs:152–206

**Commits** · `e6a886daa`

- intervals.rs L152 (`crates/lucene-search/src/exec/intervals.rs#L152`) · M74820, M74821, M74822, M74823, M74824, M74825, M74826, M74827, M74828, M74829

<a id="span-iv_fixture_score"></a>
## Iv fixture score

The source asserts a three-document script with mixed widths, one empty document and advance to the final match. Expected frequency is recomputed by per-addition rounding, with separate assertions for saturation scoring, costs and boost bound.

Static review only. One pivot and one minimum extent are exercised by this script.

**Compared paths** · IntervalScorer.java:50–93 ↔ exec/intervals.rs:212–240

**Commits** · `e6a886daa`

- intervals.rs L212 (`crates/lucene-search/src/exec/intervals.rs#L212`) · M74830

<a id="span-compact_span_field"></a>
## Compact span field

The Rust compact query follows the first branch recursively to choose the field. The segment adapter builds a leaf context from supplied streams, statistics and norms, invokes the compact scorer with boost one and zips returned document and score vectors.

Field lookup follows leftmost depth. Adapter materialization scales with returned hits. It supplies no reader, cache or custom similarity.

**Compared paths** · SpanTermQuery.java:75–94, SpanNearQuery.java:119–150 and SpanWeight.java:195–214 ↔ exec/span.rs:48–55,697–704,894–922

**Commits** · `d3f326980`

- span.rs L48 (`crates/lucene-search/src/exec/span.rs#L48`) · M75412, M75442, M75445

<a id="span-compact_span_open"></a>
## Compact span open

Rust chooses a lazy postings cursor with a document stream and local frequency above one, otherwise tries flat decoded positions. Absent sources exhaust immediately. Advance leaves an aligned cursor in place, while flat traversal increments the index until reaching target.

Flat storage scales with decoded postings. The lazy branch delegates seeking to the codec and next uses its own cursor step.

**Compared paths** · SpanTermQuery.java:132–163 and TermSpans.java:49–71 ↔ exec/span.rs:87–146

**Commits** · `e6a886daa`, `4f1a01cc0`

- span.rs L87 (`crates/lucene-search/src/exec/span.rs#L87`) · M75413, M75414, M75415

<a id="span-compact_span_access"></a>
## Compact span access

Frequency and positional reads both check that the current document equals the requested ID. Lazy frequency is drawn from the cursor, flat frequency from range length. Positions append from cursor decode or a flat range slice.

Frequency lookup is constant time after positioning. Decoding or copying is proportional to the positions returned.

**Compared paths** · TermSpans.java:49–90 ↔ exec/span.rs:150–189

**Commits** · `e6a886daa`

- span.rs L150 (`crates/lucene-search/src/exec/span.rs#L150`) · M75416, M75417

<a id="span-compact_span_stream"></a>
## Compact span stream

Rust offers lazy-cursor position reads, optional buffered stepping, payload lookup and combined position plus payload. Streaming requires a pay stream and successful cursor setup. Nonlazy cursors return absent optional results or explicit errors on mandatory streaming calls.

Per-step codec refill cost varies. The streaming capability check is separate from the fallback occurrence path.

**Compared paths** · TermSpans.java:79–90,116–118 and PayloadScoreQuery.java:224–236 ↔ exec/span.rs:196–255

**Commits** · `2e2170b21`, `1561bf12a`, `f68e9613f`

- span.rs L196 (`crates/lucene-search/src/exec/span.rs#L196`) · M75418, M75419, M75420, M75421, M75422, M75423

<a id="span-compact_span_occurrence"></a>
## Compact span occurrence

Rust clears the destination, checks position input and cursor alignment and tries decoding full occurrence metadata. Unsupported cursor decoding may fall back to a per-document field lookup when frequency is positive. Java collects metadata from the positioned posting.

Rust occurrence storage scales with per-document frequency and payload bytes. Errors other than unsupported decoding propagate.

**Compared paths** · SpanWeight.java:278–299 and TermSpans.java:116–118 ↔ exec/span.rs:262–292 and spans/mod.rs:290–304

**Commits** · `2e2170b21`

- span.rs L262 (`crates/lucene-search/src/exec/span.rs#L262`) · M75424

<a id="span-compact_span_walk"></a>
## Compact span walk

Term-only disjunctions recursively count multiplicity in a vector indexed by distinct term and can use weighted posting frequencies. The approximation takes the minimum across OR subtrees and repeatedly raises a Near target to the maximum child document until aligned or exhausted. Java OR uses a document priority queue.

A Rust OR pass visits all branches. Near may take multiple passes. Repeated leaf indices share an underlying source in the compact representation.

**Compared paths** · SpanOrQuery.java:167–216, ConjunctionSpans.java:34–102 and SpanScorer.java:88–117 ↔ exec/span.rs:297–347,782–825

**Commits** · `f272cb854`

- span.rs L297 (`crates/lucene-search/src/exec/span.rs#L297`) · M75425, M75426, M75427

<a id="span-compact_span_emit"></a>
## Compact span emit

Term occurrences become half-open unit spans with width zero. OR sorts appended emissions by boundaries and keeps multiplicity. Near builds reusable clause buffers, short-circuits missing spans and scores ordered gaps or unordered extent. Reciprocal width contributions round to float per addition.

The adapter keeps up to eight slice descriptors on stack. Position and emission buffers scale with decoded hits and nested clauses. OR sorting adds ordering work.

**Compared paths** · TermSpans.java:98–108, SpanOrQuery.java:337–363, NearSpansOrdered.java:101–145, NearSpansUnordered.java:90–107,160–163 and SpanScorer.java:88–117 ↔ exec/span.rs:383–460,652–658

**Commits** · `f272cb854`

- span.rs L383 (`crates/lucene-search/src/exec/span.rs#L383`) · M75429, M75430, M75438

<a id="span-compact_span_pair"></a>
## Compact span pair

Each pair side accepts a term or two-term alternation. Two peekable streams merge each side without deduplication. The scorer checks distance minus one against slop and uses the inclusive extent in reciprocal weighting. A flag selects how to advance exact ties.

Linear in consumed positions after input decode. Heap-head and clause-order tie policies are distinguished by the caller.

**Compared paths** · NearSpansUnordered.java:49–107,127–163 ↔ exec/span.rs:469–492,516–539

**Commits** · `35fed5e71`

- span.rs L469 (`crates/lucene-search/src/exec/span.rs#L469`) · M75431, M75432, M75434

<a id="span-compact_span_ordered"></a>
## Compact span ordered

Fused ordered scoring requires at least two term clauses. For each first occurrence, followers advance monotonically to the first nonoverlapping position. A specialized pair loop or per-clause cursors accumulate gaps. Zero slop counts unit contributions up to 2^24, otherwise contributions are rounded at each addition.

Time scales with first occurrences times clause count plus follower advances. Cursor storage switches from inline to heap above eight clauses.

**Compared paths** · NearSpansOrdered.java:63–130 and SpanScorer.java:98–117 ↔ exec/span.rs:543–647

**Commits** · `25d68a80d`

- span.rs L543 (`crates/lucene-search/src/exec/span.rs#L543`) · M75435, M75436, M75437

<a id="span-compact_span_test_helpers"></a>
## Compact span test helpers

The test helpers construct field f term maps, sort and deduplicate query keys, clone associated position arrays and compute emissions plus their frequency sum.

These helpers supply already resolved positions. They do not exercise document approximation or leaf decoding.

**Compared paths** · SpanScorer.java:88–117 ↔ exec/span.rs:662–680 and exec/span/tests.rs:4–13

**Commits** · `f272cb854`, `cf85e49ba`

- span.rs L662 (`crates/lucene-search/src/exec/span.rs#L662`) · M75439, M75440
- tests.rs L4 (`crates/lucene-search/src/exec/span/tests.rs#L4`) · M75402, M75403

<a id="span-compact_span_test_order"></a>
## Compact span test order

A seeded 3000-round Rust test compares fused and materialized ordered frequency bits, using sorted deduplicated positions, repeated term choices, ordinary widths and periodic nine-slot cases. It explicitly checks shape rejections, absent leaves and empty approximation.

Source read only. The comparison oracle is the Rust emission walk. Rounds divisible by 50 are even, so the long clause-count expression selects nine.

**Compared paths** · NearSpansOrdered.java:63–130 ↔ exec/span/tests.rs:19–98

**Commits** · `25d68a80d`, `cf85e49ba`

- tests.rs L19 (`crates/lucene-search/src/exec/span/tests.rs#L19`) · M75404

<a id="span-compact_span_test_semantics"></a>
## Compact span test semantics

The assertions specify term width zero, repeated OR entries in boundary order, ordered gap versus unordered extent, rejection of missing or too-distant clauses and rounding after repeated thirds.

Static examples supply positions directly. They do not exercise read-ahead across documents.

**Compared paths** · TermSpans.java:98–108, SpanOrQuery.java:337–363 and SpanScorer.java:88–117 ↔ exec/span/tests.rs:101–160

**Commits** · `cf85e49ba`

- tests.rs L101 (`crates/lucene-search/src/exec/span/tests.rs#L101`) · M75405, M75406, M75407, M75408

<a id="span-compact_span_test_pair"></a>
## Compact span test pair

The pair assertion varies four slops, two distinct or repeated leaf-index configurations and three position lists drawn from four cases each. It compares frequency bits from the clause-order pair path and generic Rust emissions.

Source read only. The comparison fixes heap_ties to false and uses a Rust reference.

**Compared paths** · NearSpansUnordered.java:54–107 ↔ exec/span.rs:928–956

**Commits** · `35fed5e71`

- span.rs L928 (`crates/lucene-search/src/exec/span.rs#L928`) · M75446

<a id="span-compact_span_test_field"></a>
## Compact span test field

The compact field test checks the first term, first branch and empty OR. A separate segment case supplies global term statistics with empty local fields and no positions input and expects zero hits.

The mixed-field case inspects the field helper alone. Java compound construction has a common-field guard.

**Compared paths** · SpanNearQuery.java:119–150,211–232 ↔ exec/span/tests.rs:163–189

**Commits** · `cf85e49ba`

- tests.rs L163 (`crates/lucene-search/src/exec/span/tests.rs#L163`) · M75409, M75410

<a id="span-compact_span_test_occurrences"></a>
## Compact span test occurrences

The fixture code walks segments and three terms, comparing occurrence arrays with the field reader. A separate cursor checks streamed positions and payloads or nonlazy errors. A read at the next unaligned ID must leave an empty result.

Source read only. Both expected and actual values use the Rust codec.

**Compared paths** · TermSpans.java:79–118 and PayloadScoreQuery.java:224–236 ↔ exec/span/tests.rs:195–255

**Commits** · `2e2170b21`, `cf85e49ba`

- tests.rs L195 (`crates/lucene-search/src/exec/span/tests.rs#L195`) · M75411

<a id="span-node_span_stats"></a>
## Node span stats

Rust sorts and deduplicates weight term keys, filters positive document frequencies and requests collection statistics for the reported field. Scored mode builds the selected similarity and norm cursor when inputs exist. Java builds from term states with collection-statistic fallback paths.

Rust key preparation costs sorting plus term lookups. Unscored mode skips similarity setup. Masked fields require separate attention.

**Compared paths** · SpanWeight.java:94–176,195–214 ↔ exec/spans.rs:31–66,222–244 and exec/extended.rs:57–89

**Commits** · `4f1a01cc0`, `80d7887d5`

- spans.rs L31 (`crates/lucene-search/src/exec/spans.rs#L31`) · M75455, M75469

<a id="span-node_span_frequency"></a>
## Node span frequency

Frequency is cached by document, accumulating reciprocal one-plus-width while applying span callbacks when similarity is present. Norm defaults to one. Payload scoring can return just the reduced payload or multiply by the similarity score. Both scorers expose an infinite upper bound.

Per-document work depends on matching positions and payload collection. Repeated score calls reuse frequency.

**Compared paths** · SpanScorer.java:74–142 and PayloadScoreQuery.java:248–294 ↔ exec/spans.rs:103–128,153–175 and spans/mod.rs:1914–1923

**Commits** · `4f1a01cc0`

- spans.rs L103 (`crates/lucene-search/src/exec/spans.rs#L103`) · M75456, M75457, M75458, M75466, M75467

<a id="span-node_span_delegation"></a>
## Node span delegation

A shared dispatch macro delegates document state, movement, cost and two-phase capability, confirmation and match cost to either plain or payload spans. Java exposes its spans iterator and optional two-phase view.

Delegation has constant wrapper cost. The selected underlying spans determine position and skip work.

**Compared paths** · SpanScorer.java:55–68 and ConjunctionSpans.java:44–105 ↔ exec/spans.rs:82–89,132–152

**Commits** · `4f1a01cc0`

- spans.rs L132 (`crates/lucene-search/src/exec/spans.rs#L132`) · M75459, M75460, M75461, M75462, M75463, M75464, M75465

<a id="span-node_span_factory"></a>
## Node span factory

Rust resolves the effective weight, builds spans, initializes an empty frequency cache and installs payload decoding and reduction when scored. For ordinary roots the generic sink builds a scorer specialized to the returned spans implementation.

The sink reduces dispatch at common roots. Payload and other boxed paths have separate setup.

**Compared paths** · SpanWeight.java:195–214 and PayloadScoreQuery.java:117–125,188–198 ↔ exec/spans.rs:182–215,358–389

**Commits** · `4f1a01cc0`, `80d7887d5`

- spans.rs L182 (`crates/lucene-search/src/exec/spans.rs#L182`) · M75468, M75474

<a id="span-node_span_payload_check"></a>
## Node span payload check

The Rust guard picks the scored or unscored weight after wrapper handling. A payload-check root rejects an existing field lacking positions before building its scorer. A missing field passes this guard.

Field metadata lookup only. Inner filtering and per-payload comparisons occur in the spans layer.

**Compared paths** · SpanPayloadCheckQuery.java:157–193 ↔ exec/spans.rs:251–268 and spans/mod.rs:1895–1909

**Commits** · `d7b8ec5d0`

- spans.rs L251 (`crates/lucene-search/src/exec/spans.rs#L251`) · M75470

<a id="span-node_span_pair_gate"></a>
## Node span pair gate

Eligible Near pairs convert same-field terms and, for unordered pairs, two-term alternatives to the compact form. Conversion requires unsigned slop. Ordered selection also checks a top-level request and local document frequency at least 50000 for both terms.

The scorer gate requires scoring, no profiling and segment size 150000 through 2000000. Eligibility checks can seek two terms before the scorer opens them.

**Compared paths** · SpanNearQuery.java:211–251 ↔ exec/spans.rs:272–323,329–353

**Commits** · `35fed5e71`, `82f10f421`

- spans.rs L272 (`crates/lucene-search/src/exec/spans.rs#L272`) · M75471, M75472

<a id="span-node_span_bm25_explain"></a>
## Node span bm25 explain

The default BM25 detail builder creates one IDF node per statistic, accumulates in double, emits an optional boost and derives TF from frequency, length, average length and default parameters. The supplied root value is preserved separately.

Linear in term statistics. The norm-absent branch assigns the unnormed length constant to both length fields.

**Compared paths** · SpanWeight.java:222–245 and BM25Similarity.java:264–293 ↔ exec/spans.rs:395–464

**Commits** · `4f1a01cc0`

- spans.rs L395 (`crates/lucene-search/src/exec/spans.rs#L395`) · M75475

<a id="span-node_span_explain"></a>
## Node span explain

Rust advances and confirms until the first true candidate at or after target, then checks equality. Scored payload explanations force collection and optionally recurse into the inner explanation. Plain paths select custom similarity details or BM25. Unscored paths unwrap payload scoring and report a zero-valued match.

Product explanation can traverse the inner query again. Nonmatching targets can require inspection of later candidates.

**Compared paths** · SpanWeight.java:222–254 and PayloadScoreQuery.java:170–186 ↔ exec/spans.rs:469–576

**Commits** · `4f1a01cc0`, `1aef5b722`

- spans.rs L469 (`crates/lucene-search/src/exec/spans.rs#L469`) · M75476, M75477, M75478

<a id="span-node_span_matches_collect"></a>
## Node span matches collect

Rust verifies the requested document, walks its spans, collects leaf term queries with position and offsets, stable-sorts terms by position and stores inclusive span ends. A shared result vector supplies subsequent field iterators. Java collects inner terms on demand per current span.

Rust storage includes all collected records and copied term bytes for the document. The shared vector supports repeated iterators.

**Compared paths** · SpanWeight.java:264–305,386–393 ↔ exec/spans.rs:598–616,751–791

**Commits** · `f40842239`

- spans.rs L598 (`crates/lucene-search/src/exec/spans.rs#L598`) · M75479, M75480, M75496

<a id="span-node_span_matches_outer"></a>
## Node span matches outer

Rust outer iteration indexes the shared result vector, reports current boundaries and first and last term offsets, and returns the outer query. A submatch request copies current position and offset tuples and clones term references.

Boundary access is constant time. Creating a subiterator scales with terms in the current span.

**Compared paths** · SpanWeight.java:302–339,381–384 ↔ exec/spans.rs:637–690

**Commits** · `f40842239`

- spans.rs L637 (`crates/lucene-search/src/exec/spans.rs#L637`) · M75481, M75482, M75483, M75484, M75485, M75486, M75487, M75488

<a id="span-node_span_matches_inner"></a>
## Node span matches inner

Term iteration advances through owned records. Each submatch has equal start and end position, paired offsets and a term query. Rust uses negative bounds and the enclosing span query before the first entry.

Constant-time access per stored term. Exhaustion leaves the index at its previous valid record.

**Compared paths** · SpanWeight.java:339–378 ↔ exec/spans.rs:702–737

**Commits** · `f40842239`

- spans.rs L702 (`crates/lucene-search/src/exec/spans.rs#L702`) · M75489, M75490, M75491, M75492, M75493, M75494, M75495

<a id="span-node_span_test_matches"></a>
## Node span test matches

A synthetic two-term span checks pre-first sentinels, inclusive boundaries, offsets, query identity and final iterator state. Reader-backed assertions check missing terms, empty OR and a term present in only some documents.

Static assertions only. The fixture scans one segment for presence and does not measure allocation.

**Compared paths** · SpanWeight.java:265–389 ↔ exec/spans/tests.rs:8–109

**Commits** · `f40842239`, `cf85e49ba`

- tests.rs L8 (`crates/lucene-search/src/exec/spans/tests.rs#L8`) · M75448, M75449, M75450

<a id="span-node_span_test_pair"></a>
## Node span test pair

The source compares ordered compact and lazy hit IDs and score bits across three pairs and four slops. Additional checks cover unordered-only alternative conversion, clause count and dense eligibility for missing, sparse or compound clauses.

The compact pair is invoked directly in the comparison. The fixture does not demonstrate production routing at the size thresholds.

**Compared paths** · SpanNearQuery.java:211–251 ↔ exec/spans/tests.rs:112–163,257–300

**Commits** · `82f10f421`, `8d85cb797`

- tests.rs L112 (`crates/lucene-search/src/exec/spans/tests.rs#L112`) · M75451, M75453, M75454

<a id="span-node_span_test_stats"></a>
## Node span test stats

Assertions cover empty and absent inputs, infinite maximum, non-two-phase term cost, equality of score and explanation root, boost and unnormed length text, custom similarity detail and unscored match or miss.

Static source only. The BM25 text checks boost and field length without recomputing every explanatory child.

**Compared paths** · SpanWeight.java:103–134,222–254 and SpanScorer.java:135–142 ↔ exec/spans/tests.rs:169–254

**Commits** · `4f1a01cc0`, `cf85e49ba`

- tests.rs L169 (`crates/lucene-search/src/exec/spans/tests.rs#L169`) · M75452

