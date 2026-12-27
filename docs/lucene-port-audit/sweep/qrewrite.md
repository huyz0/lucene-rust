# Boolean rewrite fixtures and leaf constructors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qrewrite-test-simplification"></a>
## Test simplification

Fixtures unwrap one optional at minimum zero or one, reject unreachable minima, retain an exclusion beside a required term and distinguish pure-negative inputs from those becoming negative after child rewrite.

The expected Java reasons are structural diagnostics. No scorer is invoked.

**Compared paths** · query/tests.rs:328–434 and BooleanQuery.java:275–340,615–635

**Commits** · `cf85e49ba`

- tests.rs L328 (`crates/lucene-search/src/query/tests.rs#L328`) · M78972, M78973, M78974, M78975, M78976, M78977, M78978

<a id="qrewrite-test-exclusion-deduplication"></a>
## Test exclusion deduplication

Inputs repeat exclusions directly and inside both inlineable and non-inlineable Boolean children. Java uses a set for prohibited clauses. Rust compares rewritten whole queries with the same set semantics.

These whole-query comparisons cannot distinguish a retained duplicate exclusion or a different exclusion order. Direct vector assertions would be needed to establish the physical compaction promised by the names.

**Compared paths** · query/tests.rs:437–550, query/equality.rs:81–88 and BooleanQuery.java:343–362,734–741

**Commits** · `cf85e49ba`, `3f59e1f06`

- tests.rs L437 (`crates/lucene-search/src/query/tests.rs#L437`) · M78979, M78980, M78981, M78982

<a id="qrewrite-test-child-failures"></a>
## Test child failures

A required MatchNoDocs keeps its own reason and collapses the parent. In optional and prohibited positions it disappears while other children survive.

These cases exercise fixed no-hit children rather than misses determined by the reader.

**Compared paths** · query/tests.rs:553–600 and BooleanQuery.java:307–340

**Commits** · `cf85e49ba`

- tests.rs L553 (`crates/lucene-search/src/query/tests.rs#L553`) · M78983, M78984

<a id="qrewrite-test-flattening"></a>
## Test flattening

The fixtures flatten a pure disjunction but retain grouped children with internal requirements, exclusions, filters or a higher minimum. An outer minimum above one also preserves grouped voting.

The direct child vector comparison in the impure cases is stronger than testing final membership on one sample document.

**Compared paths** · query/tests.rs:603–719 and BooleanQuery.java:551–576

**Commits** · `cf85e49ba`

- tests.rs L603 (`crates/lucene-search/src/query/tests.rs#L603`) · M78985, M78986, M78987

<a id="qrewrite-test-conflict"></a>
## Test conflict

Checks required and filtered conflicts with exclusions, including a wrapped required term. A prohibited universal clause rejects everything and different term bytes do not cause a contradiction.

Coverage is limited to the exercised wrappers and identity rules.

**Compared paths** · query/tests.rs:722–765,1131–1165 and BooleanQuery.java:365–385

**Commits** · `cf85e49ba`

- tests.rs L722 (`crates/lucene-search/src/query/tests.rs#L722`) · M78988, M79004, M79005

<a id="qrewrite-test-filter-compaction"></a>
## Test filter compaction

A lone filter becomes a zero-boost constant. Multiple positive filters still admit hits and a failed filter preserves its reason. The tests check deduplication, MUST overlap and retaining one universal constraint even with differing stored bounds or nested wrappers.

The explicit filter-vector comparison checks physical duplicates. The universal examples exercise rewrite with synthetic segment sizes.

**Compared paths** · query/tests.rs:770–929 and BooleanQuery.java:285–342,387–409

**Commits** · `cf85e49ba`, `10e28bfb2`

- tests.rs L770 (`crates/lucene-search/src/query/tests.rs#L770`) · M78989, M78990, M78991, M78992, M78993, M78994, M78995

<a id="qrewrite-test-promotion"></a>
## Test promotion

A matching optional and filter become required and lower the outstanding threshold without underflow. When all remaining optionals are required they move to MUST. A universal scoring clause over filters becomes constant scoring while retaining its boost and separate optionals.

The cases protect score-bearing occurrences during membership simplification. They assume equality of the promoted children.

**Compared paths** · query/tests.rs:932–1021,1168–1189 and BooleanQuery.java:410–437,505–549,615–635

**Commits** · `cf85e49ba`

- tests.rs L932 (`crates/lucene-search/src/query/tests.rs#L932`) · M78996, M78997, M78998, M78999, M79006

<a id="qrewrite-test-inlining"></a>
## Test inlining

Under a filter, inner MUST becomes a filter too. Under MUST, required scores and filters remain separate. An only required disjunction can transfer its optional minimum, including the implicit one needed when a separate constraint remains.

Direct occurrence checks distinguish scored and unscored placement. Additional clauses can change eligibility.

**Compared paths** · query/tests.rs:1024–1128 and BooleanQuery.java:577–614,637–664

**Commits** · `cf85e49ba`, `774c47c43`

- tests.rs L1024 (`crates/lucene-search/src/query/tests.rs#L1024`) · M79000, M79001, M79002, M79003

<a id="qrewrite-test-boost-sum"></a>
## Test boost sum

Repeated MUST scores sum, nested boosts multiply before grouping, and a sum of one sheds its wrapper. Repeated SHOULD clauses subject to a minimum of two first remain votes. The last fixture inspects first-seen output order directly.

Java uses a map for grouping. First-seen vector order is a Rust property and does not establish identical iteration order in Java.

**Compared paths** · query/tests.rs:1192–1343 and BooleanQuery.java:438–501

**Commits** · `cf85e49ba`

- tests.rs L1192 (`crates/lucene-search/src/query/tests.rs#L1192`) · M79007, M79008, M79009, M79010, M79011, M79012, M79013

<a id="qrewrite-test-recursive-rewrite"></a>
## Test recursive rewrite

The fixtures distinguish empty, single and multiple required children and recurse through nested Booleans, dismax, constant and boost wrappers. They also cover dismax tie one, removal of no-hit disjuncts, idempotent zero boost and recognition of unchanged leaf forms.

Rust structural rewrite is independent of reader-dependent expansion. The last construction check measures only clause count.

**Compared paths** · query/tests.rs:1346–1505, BooleanQuery.java:275–340, DisjunctionMaxQuery.java:258–304 and BoostQuery.java:75–101

**Commits** · `cf85e49ba`, `774c47c43`

- tests.rs L1346 (`crates/lucene-search/src/query/tests.rs#L1346`) · M79014, M79015, M79016, M79017, M79018, M79019, M79020, M79021, M79022

<a id="qrewrite-test-term-set"></a>
## Test term set

The constructor is expected to sort and deduplicate repeated byte strings. A manually built reversed list must fail the sorted-set predicate.

This verifies canonical construction and detection only. Downstream paths may rebuild containers as EX138 shows.

**Compared paths** · query/tests.rs:1508–1520 and TermInSetQuery.java:90–144

**Commits** · `e6d623afb`

- tests.rs L1508 (`crates/lucene-search/src/query/tests.rs#L1508`) · M79023

<a id="qrewrite-test-scored-width"></a>
## Test scored width

Fixture widths reach 1,024. Probe counters exercise term and phrase grouping, byte keys, frequency overrides and explicit boosts near the float precision boundary. A higher optional minimum prevents premature aggregation of repeated votes.

Probe count does not bound total bytes hashed. Direct helper inputs can exceed the default query limit.

**Compared paths** · query/tests.rs:1523–1569,1626–1639, query.rs:1345–1415 and BooleanQuery.java:438–501

**Commits** · `681dbc9c4`, `774c47c43`, `3f59e1f06`

- tests.rs L1523 (`crates/lucene-search/src/query/tests.rs#L1523`) · M79024, M79025, M79026, M79030

<a id="qrewrite-test-set-width"></a>
## Test set width

Cases cover deduplication and promotion, disjoint exclusions, many duplicates among at most eight keys, point ranges mixed with a boost, wrapper avoidance on terms and indexed dismax membership. Some direct inputs reach 4,096 entries.

Counter budgets are Rust-specific regression checks. They measure neither elapsed time nor Java operation counts.

**Compared paths** · query/tests.rs:1572–1623,1642–1680 and BooleanQuery.java:343–436

**Commits** · `681dbc9c4`, `774c47c43`, `3f59e1f06`

- tests.rs L1572 (`crates/lucene-search/src/query/tests.rs#L1572`) · M79027, M79028, M79029, M79031, M79032

<a id="qrewrite-test-partial-groups"></a>
## Test partial groups

Cases preserve equality of signed zeros and separate NaN-bearing queries. They exercise grouping, exclusion and promotion for ranges, fixed hits, wrappers, intervals and spans. The collision fixture uses a linear Rust equality oracle for reordered alternatives, wildcard options and different rewrite modes.

Self-consistency of indexing and equality cannot detect an equality definition that loses semantics. Probe bounds cover the stated distributions.

**Compared paths** · query/tests.rs:1683–1856, query/partial.rs:17–55 and BooleanQuery.java:343–499

**Commits** · `3f59e1f06`

- tests.rs L1683 (`crates/lucene-search/src/query/tests.rs#L1683`) · M79033, M79034, M79035, M79036

<a id="qrewrite-test-multisets"></a>
## Test multisets

Reordering and duplicates leave filter and prohibited sets unchanged. Scoring lists and dismax retain multiplicity. Tests compare structural hashes, minimum thresholds and changes to counts. The span helper checks indexed membership and compaction against a direct scan of ten span shapes.

The linear oracle uses Rust equality. This checks compatibility across containers, without establishing Java behavior for each nested operand.

**Compared paths** · query/tests.rs:1859–1976, query/equality.rs:16–106 and BooleanQuery.java:723–762

**Commits** · `3f59e1f06`

- tests.rs L1859 (`crates/lucene-search/src/query/tests.rs#L1859`) · M79037, M79038, M79039

<a id="qrewrite-test-scan-cutoff"></a>
## Test scan cutoff

Numeric ranges switch from pairwise probes through sixteen entries to indexed grouping above that bound. Flat Boolean groups check buffer identity and zero child rewrites. Nested groups must still inline. NaN-bearing clauses check explicit no-score change tracking without reflexive equality.

The threshold is an implementation choice. Pointer stability for these inputs says little about scratch allocations elsewhere.

**Compared paths** · query/tests.rs:1979–2051, query.rs:1345–1415 and BooleanQuery.java:438–501

**Commits** · `681dbc9c4`, `3f59e1f06`

- tests.rs L1979 (`crates/lucene-search/src/query/tests.rs#L1979`) · M79040, M79041, M79042

<a id="qrewrite-test-sibling-order"></a>
## Test sibling order

The fixture compares nested three-child Boolean and dismax groups through depth 32, reversing two terminal siblings at every level. It expects three bucket comparisons per level.

The counter excludes structural hash construction and sorting of child keys. It measures a specific component of equality.

**Compared paths** · query/tests.rs:2054–2072, query/equality.rs:16–98 and BooleanQuery.java:734–762

**Commits** · `3f59e1f06`

- tests.rs L2054 (`crates/lucene-search/src/query/tests.rs#L2054`) · M79043

<a id="qrewrite-test-filter-reuse"></a>
## Test filter reuse

The captured local fixture checks a bound on set probes for disjoint filters and exclusions, then requires a contradiction when one prohibited term occurs among repeated filters at several cardinalities.

3f59e1f06 is historical context for the index. This particular fixture is in the local snapshot. It has not been run.

**Compared paths** · query/tests.rs:2075–2097 in captured changes and BooleanQuery.java:343–384

**Commits** · `3f59e1f06`

- tests.rs L2075 (`crates/lucene-search/src/query/tests.rs#L2075`) · M79044

<a id="qrewrite-term-construction"></a>
## Term construction

Rust takes ownership of the supplied field and byte string. An explicit frequency can be attached for scoring instead of passing Java TermStates. Fresh terms default to no override.

The scalar override does not supply postings positions or reader identity. Key equality must preserve this extra statistic.

**Compared paths** · query.rs:25–38 and TermQuery.java:270–311

**Commits** · `a37e4abc2`, `b69f358b5`

- query.rs L25 (`crates/lucene-search/src/query.rs#L25`) · M79045, M79046

<a id="qrewrite-pattern-construction"></a>
## Pattern construction

Rust constructors store the field and pattern or prefix bytes and defer matching. Java wraps a term in an automaton query and builds a recognizer during construction.

Construction cost is shifted to expansion. Counting the constructor alone would omit pattern interpretation.

**Compared paths** · query.rs:77–82,135–140, WildcardQuery.java and PrefixQuery.java

**Commits** · `a3b24ba31`, `2988c4e2d`

- query.rs L77 (`crates/lucene-search/src/query.rs#L77`) · M79047, M79048

