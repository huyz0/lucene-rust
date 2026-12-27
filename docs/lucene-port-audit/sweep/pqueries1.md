# Queries and function scoring

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries1-pqueries1-common-options"></a>
## Pqueries1 common options

Initialize boosts to one, group minima to zero, reject MUST_NOT for either occurrence and append supplied field and bytes in order. Rust owns each pair and leaves optional count tables absent.

FILTER is not rejected by the constructors. A null Term has no Rust value counterpart.

**Compared paths** · CommonTermsQuery.java:61–102 and common_terms.rs:18–79

**Commits** · `59f2e9b84`, `8edfa28a9`

- CommonTermsQuery.java L80 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L80`) · M32022, M32023

<a id="pqueries1-pqueries1-common-rewrite"></a>
## Pqueries1 common rewrite

Empty input returns MatchNoDocs and a singleton becomes a term. Otherwise seek each term across leaves, classify by frequency and build low and high groups. Java can carry TermStates forward. Rust sums frequencies and creates owned term clauses before rewriting groups.

Term-state storage and later dictionary access differ. The direct rewrite and the enclosing searcher's clause checks are separate boundaries. EX158 confirmed by disjunction and cache. With 1025 copies of f:a, both SHOULD, threshold 1 and one matching document, Java BooleanQuery:74–86 rejects group construction. Rust query.rs:1906–1920 sums boosts before index_searcher.rs:1139 checks size and can return the hit. Commit 59f2e9b84 explicitly rewrites groups.

**Compared paths** · CommonTermsQuery.java:104–118,145–204,206–242,387–388 and common_terms.rs:106–208, rescorer.rs:853

**Commits** · `59f2e9b84`, `8edfa28a9`

- CommonTermsQuery.java L104 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L104`) · M32024

<a id="pqueries1-pqueries1-common-visit"></a>
## Pqueries1 common visit

Java filters by accepted field then makes one SHOULD callback for a nonempty selection. The unrevised Rust extended variant takes the generic leaf branch. Rewritten term clauses have separate dispatch.

Direct visitation and visitation after reader expansion must be distinguished.

**Compared paths** · CommonTermsQuery.java:120–128 and common_terms.rs:240–246, query_visitor.rs:509–585,733–737

**Commits** · `59f2e9b84`, `2e0ed42ae`

- CommonTermsQuery.java L120 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L120`) · M32025

<a id="pqueries1-pqueries1-common-minimum"></a>
## Pqueries1 common minimum

For each optional group, use a count at or above one, zero directly or a scaled floating minimum. Rust first checks the per-count override and otherwise uses a nonnegative floor after adding one half in float precision.

Overrides emulate a subclass. The nearest-half boundary in native arithmetic is covered by EX208.

**Compared paths** · CommonTermsQuery.java:130–143 and common_terms.rs:82–100,160–177

**Commits** · `59f2e9b84`, `8edfa28a9`

- CommonTermsQuery.java L130 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L130`) · M32026, M32027, M32028

<a id="pqueries1-pqueries1-common-minimum-access"></a>
## Pqueries1 common minimum access

Store the two independent raw float minima. Java setters and getters do no conversion. Rust exposes fields consumed when optional groups are populated.

Readback of the raw minimum does not account for a Rust per-count override.

**Compared paths** · CommonTermsQuery.java:255–286 and common_terms.rs:27–39,70–73,160–173

**Commits** · `59f2e9b84`, `8edfa28a9`

- CommonTermsQuery.java L255 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L255`) · M32031, M32032, M32033, M32034

<a id="pqueries1-pqueries1-common-access"></a>
## Pqueries1 common access

Expose ordered terms, threshold, occurrence modes and separate group boosts. Java returns an unmodifiable list view. Rust exposes the owned vector and scalar fields.

Access visibility differs, particularly post-construction changes through mutable Rust ownership.

**Compared paths** · CommonTermsQuery.java:289–318 and common_terms.rs:19–28,63–71

**Commits** · `59f2e9b84`

- CommonTermsQuery.java L289 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L289`) · M32035, M32036, M32037, M32038, M32039, M32040

<a id="pqueries1-pqueries1-common-display"></a>
## Pqueries1 common display

Join field-qualified terms with commas, add parentheses for a positive low minimum and append both raw minima if either is positive. Java delegates bytes to Term rendering. Rust formats lossy UTF-8 directly.

Rendering is linear in total text length. Restrict string comparisons to ordinary decodable terms.

**Compared paths** · CommonTermsQuery.java:320–344, Term.java:108–123 and common_terms.rs:212–238

**Commits** · `59f2e9b84`

- CommonTermsQuery.java L320 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L320`) · M32041

<a id="pqueries1-pqueries1-common-equality"></a>
## Pqueries1 common equality

Compare ordered terms, modes, boosts, threshold and minima. Java uses canonical float bits for boosts and threshold, numeric equality for minima. Rust derives structural PartialEq and includes overrides. Its partial index normalizes signed zeros and checks equality within buckets.

The Rust fingerprint can omit occurrence modes because a hash hit alone does not establish equality.

**Compared paths** · CommonTermsQuery.java:346–375 and common_terms.rs:18–40, query/partial.rs:58–72,231–247

**Commits** · `59f2e9b84`, `8edfa28a9`, `3f59e1f06`

- CommonTermsQuery.java L346 (`java/queries/src/java/org/apache/lucene/queries/CommonTermsQuery.java#L346`) · M32042, M32043, M32044

<a id="pqueries1-pqueries1-match-options"></a>
## Pqueries1 match options

Retain a double values source and predicate, defaulting the estimated match cost to 100 unless supplied. Rust shares the source and callback by Arc.

Cost is a planning estimate. The constructors do not evaluate the predicate.

**Compared paths** · FunctionMatchQuery.java:45–73 and function/queries.rs:217–250

**Commits** · `951494268`

- FunctionMatchQuery.java L58 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionMatchQuery.java#L58`) · M32046, M32047

<a id="pqueries1-pqueries1-match-display"></a>
## Pqueries1 match display

Wrap the source description in the query name and visit an opaque leaf. Neither representation emits the predicate as a child query.

Rendered source text alone cannot establish predicate identity.

**Compared paths** · FunctionMatchQuery.java:75–83 and function/queries.rs:252–256, query_visitor.rs:585

**Commits** · `951494268`, `2e0ed42ae`

- FunctionMatchQuery.java L75 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionMatchQuery.java#L75`) · M32048, M32049

<a id="pqueries1-pqueries1-match-weight"></a>
## Pqueries1 match weight

Rewrite the source over the searcher, open per-leaf values without scorer input and approximate all documents. Wrap confirmation with a constant scorer at the requested boost. Rust reuses the prepared source by address.

Reader preparation is required. The scorer has no inner score for sources that require one.

**Compared paths** · FunctionMatchQuery.java:85–116 and function/mod.rs:1448–1454,1575–1583, exec/function.rs:58–65,397–425

**Commits** · `951494268`, `fdcbd8d08`

- FunctionMatchQuery.java L85 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionMatchQuery.java#L85`) · M32050, M32051

<a id="pqueries1-pqueries1-match-confirm"></a>
## Pqueries1 match confirm

Confirm only documents with an exact value and only then invoke the predicate. Rust can request a batch of values and presence flags, or fall back to successive exact requests. Report the supplied cost.

Approximation cost is maxDoc. Confirmation cost depends on the source and candidate selection.

**Compared paths** · FunctionMatchQuery.java:96–105 and exec/function.rs:318–388

**Commits** · `951494268`, `fdcbd8d08`

- FunctionMatchQuery.java L96 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionMatchQuery.java#L96`) · M32052, M32053

<a id="pqueries1-pqueries1-match-cache"></a>
## Pqueries1 match cache

Ask the original source for leaf cacheability. Rust supplies a single-reader values context and returns false if the reader is unavailable.

Eligibility by source is separate from result-cache key construction.

**Compared paths** · FunctionMatchQuery.java:111–114 and segment_cacheable.rs:72–74, function/mod.rs:1625–1633

**Commits** · `951494268`

- FunctionMatchQuery.java L111 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionMatchQuery.java#L111`) · M32054

<a id="pqueries1-pqueries1-match-hash"></a>
## Pqueries1 match hash

Java hashes source and predicate. Rust structurally hashes a source-provided equality string and the predicate data address. Both omit match cost.

Source-specific equality key implementations and callback reuse determine the effective identity. EX30 confirmed by disjunction and cache. Two MUST sources decoding raw 1 as long then double share predicate x greater than 0.5. Rust values_source.rs:507–508 and query.rs:1910 merge double(v) before preparation and admit the document. Java DoubleValuesSource:465 preserves decoders and rejects. See b50ad70cb,681dbc9c4.

**Compared paths** · FunctionMatchQuery.java:119–129 and function/queries.rs:258–264, query/partial.rs:220–222, values_source.rs:302–308

**Commits** · `951494268`, `9622ab516`, `3f59e1f06`

- FunctionMatchQuery.java L126 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionMatchQuery.java#L126`) · M32056

<a id="pqueries1-pqueries1-function-options"></a>
## Pqueries1 function options

Hold the value source and expose it directly. Format the source description without a query wrapper and report one visitor leaf.

The source may itself depend on other queries resolved by the statistics pass.

**Compared paths** · FunctionQuery.java:46–55,92–95,173–176 and function/queries.rs:33–56, query_visitor.rs:585

**Commits** · `951494268`, `2e0ed42ae`

- FunctionQuery.java L46 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionQuery.java#L46`) · M32057, M32058, M32063, M32071

<a id="pqueries1-pqueries1-function-weight"></a>
## Pqueries1 function weight

Java allocates a context per weight and invokes source preparation with the searcher. Rust builds contexts per distinct source pointer in the reader statistics pass. Bind leaf values and boost to a scorer. Neither weight is cacheable.

Shared source contexts can serve multiple leaves. Read cost depends on source initialization.

**Compared paths** · FunctionQuery.java:67–84,166–170 and function/mod.rs:1537–1574, exec/function.rs:39–52,170–184, segment_cacheable.rs:67–69

**Commits** · `951494268`

- FunctionQuery.java L67 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionQuery.java#L67`) · M32059, M32060, M32061, M32070

<a id="pqueries1-pqueries1-function-all"></a>
## Pqueries1 function all

Start at document minus one, enumerate all IDs below leaf maxDoc and terminate at the sentinel. Rust represents iteration and the current ID in the scorer and stores one values handle.

Live document filtering is external to this raw iterator.

**Compared paths** · FunctionQuery.java:110–127 and exec/function.rs:83–88,120–137,171–184

**Commits** · `951494268`

- FunctionQuery.java L110 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionQuery.java#L110`) · M32064, M32065, M32066

<a id="pqueries1-pqueries1-function-score"></a>
## Pqueries1 function score

Return zero for negative or NaN source values, multiply nonnegative values by boost, and expose an infinite upper bound. Rust's preferred batch path applies the same transform to live runs ending on 64-document boundaries.

The speed of a batch depends on source overrides. No performance measurement was made.

**Compared paths** · FunctionQuery.java:129–142 and exec/function.rs:95–118,138–167

**Commits** · `951494268`, `fdcbd8d08`

- FunctionQuery.java L129 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionQuery.java#L129`) · M32067, M32068

<a id="pqueries1-pqueries1-function-explain"></a>
## Pqueries1 function explain

Read a source explanation to sanitize negatives and NaN. Return the product with boost, the raw source explanation and boost detail. Both request the source explanation a second time. Rust clones the first for the conditional wrapper.

One selected document can still involve a large source explanation tree.

**Compared paths** · FunctionQuery.java:86–89,144–163 and exec/function.rs:764–812,871–893

**Commits** · `951494268`

- FunctionQuery.java L86 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionQuery.java#L86`) · M32062, M32069

<a id="pqueries1-pqueries1-function-identity"></a>
## Pqueries1 function identity

Java checks query class and source equality and combines the hashes. Rust compares source address or description and uses the description for structural indexing.

The source description is a display contract and can omit lookup parameters. EX144 confirmed by disjunction and cache. Two SHOULD TermFreqValueSource clauses with identical display, lookup f:a then f:b and minimum one on a document with only f:a score 2 versus Java 1. See DocFreqValueSource:76–80, function/valuesource/terms.rs:113–115,343–360, query.rs:1906–1907 and 681dbc9c4.

**Compared paths** · FunctionQuery.java:179–187 and function/queries.rs:58–62, function/mod.rs:1285–1289, query/partial.rs:211

**Commits** · `951494268`, `3f59e1f06`

- FunctionQuery.java L179 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionQuery.java#L179`) · M32072, M32073

<a id="pqueries1-pqueries1-range-constructor"></a>
## Pqueries1 range constructor

Java converts non-null Number endpoints to strings and delegates to the textual constructor. Rust accepts optional strings and copies them with the inclusion flags and shared source.

Parsing belongs to the chosen values implementation when a scorer is created. See EX147.

**Compared paths** · FunctionRangeQuery.java:55–80 and function/queries.rs:68–98

**Commits** · `951494268`

- FunctionRangeQuery.java L55 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionRangeQuery.java#L55`) · M32074, M32075

<a id="pqueries1-pqueries1-range-access"></a>
## Pqueries1 range access

Expose the same source, two optional endpoints and two inclusion flags. Rust represents the getters as directly accessible fields.

Rust fields are mutable through exclusive access. No bound normalization occurs on read.

**Compared paths** · FunctionRangeQuery.java:82–100 and function/queries.rs:72–80

**Commits** · `951494268`

- FunctionRangeQuery.java L82 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionRangeQuery.java#L82`) · M32076, M32077, M32078, M32079, M32080

<a id="pqueries1-pqueries1-range-display"></a>
## Pqueries1 range display

Render the source with bracket or brace markers and a star for each missing endpoint. Both dispatch the entire range as one visitor leaf.

Display preserves supplied bound text. It does not identify the endpoint parser.

**Compared paths** · FunctionRangeQuery.java:102–112,132–135 and function/queries.rs:100–113, query_visitor.rs:585

**Commits** · `951494268`, `2e0ed42ae`

- FunctionRangeQuery.java L102 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionRangeQuery.java#L102`) · M32081, M32085

<a id="pqueries1-pqueries1-range-equality"></a>
## Pqueries1 range equality

Compare both inclusivity flags and original optional strings. Java delegates source equality and hash to the source. Rust compares address or description and fingerprints the latter alongside the endpoints.

Numerically equal strings need not compare equal. Distinct sources with shared descriptions are covered by EX144.

**Compared paths** · FunctionRangeQuery.java:114–130 and function/queries.rs:115–123, function/mod.rs:1285–1289, query/partial.rs:212–219

**Commits** · `951494268`, `3f59e1f06`

- FunctionRangeQuery.java L114 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionRangeQuery.java#L114`) · M32082, M32083, M32084

<a id="pqueries1-pqueries1-range-weight"></a>
## Pqueries1 range weight

Create source state over the complete reader. Retrieve the stored context on each leaf. The range weight ignores the supplied boost in both implementations and disables query caching.

A surrounding constant-score operation is a separate scoring layer.

**Compared paths** · FunctionRangeQuery.java:137–150,176–179 and function/mod.rs:1448–1449,1567–1574, exec/extended.rs:240, exec/function.rs:289–311, segment_cacheable.rs:67–69

**Commits** · `951494268`

- FunctionRangeQuery.java L137 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionRangeQuery.java#L137`) · M32086, M32087, M32090

<a id="pqueries1-pqueries1-range-explain"></a>
## Pqueries1 range explain

Open one values view for the detail and a separate range scorer. Test membership first. For a match advance the exact iterator and fetch a score, then attach the values explanation on either outcome.

The source must support the getters used by the explanation. Count-only operation uses a narrower interface.

**Compared paths** · FunctionRangeQuery.java:152–166 and exec/function.rs:789–812,894–909

**Commits** · `951494268`

- FunctionRangeQuery.java L152 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionRangeQuery.java#L152`) · M32088

<a id="pqueries1-pqueries1-range-supplier"></a>
## Pqueries1 range supplier

Construct a typed range matcher over leaf values. Approximate all document IDs and confirm existence and bounds. Score using the float getter, substituting negative finite maximum for NaN or negative infinity. Rust supports batched matching and scoring.

Endpoint and ordinal conversion are delegated to typed values. Batch confirmation can omit scores when only IDs are needed.

**Compared paths** · FunctionRangeQuery.java:168–174, ValueSourceScorer.java:48–108 and exec/function.rs:190–311, function/queries.rs:143–210, function/mod.rs:710–749

**Commits** · `951494268`, `fdcbd8d08`

- FunctionRangeQuery.java L168 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionRangeQuery.java#L168`) · M32089

