# Reader functions, value contexts and function queries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qfunctions-qfun-bool-fill"></a>
## Qfun bool fill

Boolean rendering joins description and value. The reusable cell starts present and false, then stores boolVal and exists separately. Both inherit a float range matcher and cost estimate 100.

Two logical getters per fill. Cost is a hint and does not measure child lookups.

**Compared paths** · docvalues/BoolDocValues.java:79–100, FunctionValues.java:127–129,228–289 and function/docvalues.rs:589–621

**Commits** · `951494268`

- docvalues.rs L589 (`crates/lucene-search/src/function/docvalues.rs#L589`) · M76137, M76138, M76139, M76140, M76141

<a id="qfunctions-qfun-str-types"></a>
## Qfun str types

String getter is required. Six numeric casts report unsupported, bool uses existence, bytes encode optional UTF-8, and object reads only present values. Default presence is true.

An empty string and a missing string have different byte presence. Materialization takes space proportional to the returned bytes.

**Compared paths** · docvalues/StrDocValues.java:36–52, FunctionValues.java:40–103 and function/docvalues.rs:637–676

**Commits** · `951494268`

- docvalues.rs L637 (`crates/lucene-search/src/function/docvalues.rs#L637`) · M76142, M76143, M76144, M76145, M76146, M76147, M76148, M76149, M76150, M76151, M76152, M76153, M76154

<a id="qfunctions-qfun-str-fill"></a>
## Qfun str fill

Both quote displayed strings, derive mutable presence from the byte getter and inherit float range and cost 100. Rust creates a fresh byte vector for each fill while Java retains a builder.

String range matching here requires a numeric getter from a concrete type. Ordinal matching has its own implementation.

**Compared paths** · docvalues/StrDocValues.java:49–69, FunctionValues.java:127–129,228–289 and function/docvalues.rs:678–706

**Commits** · `951494268`

- docvalues.rs L682 (`crates/lucene-search/src/function/docvalues.rs#L682`) · M76155, M76156, M76157, M76158

<a id="qfunctions-qfun-ord-cursor"></a>
## Qfun ord cursor

Open wraps sorted-column errors with field context. The forward cursor checks last requested id, advances only when behind, and yields −1 for a gap. Presence and ordinal count share the same column.

Repeated ids are valid. Lookup by ordinal returns owned bytes in Rust. Exact seek and skip cost depends on the column.

**Compared paths** · docvalues/DocTermsIndexDocValues.java:44–86,189–205 and function/docvalues.rs:729–793

**Commits** · `951494268`

- docvalues.rs L729 (`crates/lucene-search/src/function/docvalues.rs#L729`) · M76159, M76160, M76161, M76162, M76163, M76164, M76165

<a id="qfunctions-qfun-ord-value"></a>
## Qfun ord value

Both clear byte results on missing ordinals and keep presence apart from contents. Rust uses owned bytes for the mutable string, copies into caller buffers and converts to text for object and debug values.

Bytes cost scales with term length. Rust uses lossy UTF-8 for text. Java leaves object conversion abstract.

**Compared paths** · docvalues/DocTermsIndexDocValues.java:88–115,162–187 and function/docvalues.rs:794–814,847–864

**Commits** · `951494268`

- docvalues.rs L794 (`crates/lucene-search/src/function/docvalues.rs#L794`) · M76166, M76167, M76168, M76169, M76171, M76172, M76173

<a id="qfunctions-qfun-ord-range"></a>
## Qfun ord range

Up to two dictionary lookups resolve exact exclusions and missing endpoints to inward insertion-point bounds. Both compare present ordinals through float conversion at match time.

Identity conversion of readable endpoints here. Adjacent ordinals above 2^24 may share a float in both implementations.

**Compared paths** · docvalues/DocTermsIndexDocValues.java:117–160 and function/docvalues.rs:817–846, function/mod.rs:743–747

**Commits** · `951494268`

- docvalues.rs L817 (`crates/lucene-search/src/function/docvalues.rs#L817`) · M76170

<a id="qfunctions-qfun-reader-source"></a>
## Qfun reader source

Reader closures reject premature value requests. Rewriting evaluates once and yields a constant double cursor with no score requirement and no leaf caching. Description survives the transition.

Rust owns the display string and renders term bytes through lossy UTF-8. Java retains parent source information in the constant.

**Compared paths** · IndexReaderFunctions.java:304–415 and function/index_reader_functions.rs:22–98

**Commits** · `951494268`

- index_reader_functions.rs L22 (`crates/lucene-search/src/function/index_reader_functions.rs#L22`) · M76174, M76175, M76176, M76177, M76178, M76179, M76180, M76181, M76182, M76183, M76184, M76185

<a id="qfunctions-qfun-reader-counts"></a>
## Qfun reader counts

Factories capture a term or select physical, live or deleted document counts. Rust sums leaves during rewrite, subtracts live from physical for deletions and seeks per available field for doc frequency.

Cost grows with leaf count at binding. Java composite maxDoc is stored and numDocs is lazily cached.

**Compared paths** · IndexReaderFunctions.java:48–78, BaseCompositeReader.java:142–166,197–207 and function/index_reader_functions.rs:101–133, function/mod.rs:1111–1145

**Commits** · `951494268`

- index_reader_functions.rs L101 (`crates/lucene-search/src/function/index_reader_functions.rs#L101`) · M76186, M76187, M76188, M76189

<a id="qfunctions-qfun-reader-freqs"></a>
## Qfun reader freqs

Term total frequency seeks each available dictionary while field sumDocFreq and docCount fold metadata. Absent fields contribute zero. Rust retains integer sums until conversion to double.

One pass over leaves per bound statistic. Integer totals beyond exact double precision may round.

**Compared paths** · IndexReaderFunctions.java:281–302, BaseCompositeReader.java:210–245 and function/index_reader_functions.rs:136–183

**Commits** · `951494268`

- index_reader_functions.rs L136 (`crates/lucene-search/src/function/index_reader_functions.rs#L136`) · M76190, M76191, M76192

<a id="qfunctions-qfun-long-total"></a>
## Qfun long total

The long source binds by summing per-field total term frequencies over leaves. Before rewrite it rejects getValues. Afterwards every doc has the same i64 value and both stages disable leaf caching and scores.

O(leaves) during rewrite and O(1) per cursor read. Requires a caller that performs source rewrite.

**Compared paths** · IndexReaderFunctions.java:85–194, BaseCompositeReader.java:249–260 and function/index_reader_functions.rs:192–264

**Commits** · `951494268`

- index_reader_functions.rs L192 (`crates/lucene-search/src/function/index_reader_functions.rs#L192`) · M76193, M76194, M76195, M76196, M76197, M76198, M76199, M76200, M76201, M76202, M76203, M76204

<a id="qfunctions-qfun-postings-freq"></a>
## Qfun postings freq

Both bind a leaf postings cursor for the exact term, use empty values if absent, and return true on the current or exactly advanced doc. Rust asks for frequencies lazily, falling back to one, and advertises cacheability.

Backward probes return false. Rust obtains fields through a running leaf or a searcher and requires document input for a present term.

**Compared paths** · IndexReaderFunctions.java:201–273 and function/index_reader_functions.rs:277–334, values_source.rs:154–188

**Commits** · `951494268`

- index_reader_functions.rs L277 (`crates/lucene-search/src/function/index_reader_functions.rs#L277`) · M76205, M76206, M76207, M76208, M76209, M76210, M76211

<a id="qfunctions-qfun-errors"></a>
## Qfun errors

Out-of-order requests carry the previous and requested id. Unsupported conversions use a distinct error carrying the Java exception name.

These helpers format errors only. Caller supplies the ordering check.

**Compared paths** · docvalues/DocTermsIndexDocValues.java:54–59, FunctionValues.java:40–67 and function/mod.rs:91–101

**Commits** · `951494268`

- mod.rs L91 (`crates/lucene-search/src/function/mod.rs#L91`) · M76212, M76213

<a id="qfunctions-qfun-fp-format"></a>
## Qfun fp format

Rust uses shortest round trips with Java exponent thresholds, adds a decimal point when needed, and searches nearby two-digit strings for single-digit subnormal floats. Doubles delegate to the shared formatter.

Bounded candidate loop for f32. No exhaustive bit-pattern equivalence inferred.

**Compared paths** · docvalues/FloatDocValues.java:70–72, DoubleDocValues.java:72–74 and function/mod.rs:109–179

**Commits** · `951494268`, `b8f703fd8`

- mod.rs L109 (`crates/lucene-search/src/function/mod.rs#L109`) · M76214, M76215, M76216, M76217

<a id="qfunctions-qfun-fp-parse"></a>
## Qfun fp parse

Java delegates to floating parsers. Rust trims low code points, splits a sign, handles NaN and Infinity, strips an optional suffix and parses a checked decimal body. Invalid input is reported as IllegalArgument.

Linear scan and temporary body string per supplied endpoint. Accepted syntax depends on both the prefilter and native parser.

**Compared paths** · FunctionValues.java:228–247, docvalues/DoubleDocValues.java:87–106 and function/mod.rs:182–237

**Commits** · `951494268`

- mod.rs L182 (`crates/lucene-search/src/function/mod.rs#L182`) · M76218, M76219, M76220, M76221

<a id="qfunctions-qfun-int-parse"></a>
## Qfun int parse

Integer endpoints go through the matching width parser, propagating failure as a number-format argument error. Rust parses borrowed decimal strings directly.

Ordinary signed decimal and overflow paths compared. No assertion of identical Unicode digit handling.

**Compared paths** · docvalues/IntDocValues.java:82–105, LongDocValues.java:86–114 and function/mod.rs:243–253

**Commits** · `951494268`

- mod.rs L243 (`crates/lucene-search/src/function/mod.rs#L243`) · M76222, M76223

<a id="qfunctions-qfun-format-arrays"></a>
## Qfun format arrays

Arrays render signed bytes or formatted floats joined by comma and space. Object display delegates by variant including null and both floating widths.

Array rendering collects one temporary string per element. Object display concerns text rather than numeric comparisons.

**Compared paths** · valuesource/ConstKnnFloatValueSource.java:47–72, ConstKnnByteVectorValueSource.java:46–71, MutableValue.java:64–65 and function/mod.rs:256–296

**Commits** · `951494268`

- mod.rs L256 (`crates/lucene-search/src/function/mod.rs#L256`) · M76224, M76225, M76226

<a id="qfunctions-qfun-mutable-payload"></a>
## Qfun mutable payload

Presence is independent of payload and default float is present zero. Duplicate owns copied bytes. Missing display uses parenthesized null while conversion returns null. Rust dates expose milliseconds as a long.

Scalar duplication is constant cost, text scales with length. Java date conversion produces a Date object.

**Compared paths** · MutableValue.java:25–39,64–65, MutableValueDate.java:26–38, MutableValueStr.java:30–47 and function/mod.rs:344–386,556–562

**Commits** · `951494268`

- mod.rs L344 (`crates/lucene-search/src/function/mod.rs#L344`) · M76227, M76228, M76229, M76230, M76240

<a id="qfunctions-qfun-mutable-order"></a>
## Qfun mutable order

Same-kind comparisons order payload first and presence on ties. Float and double transforms canonicalize NaN and order signed zeros. Byte comparison is lexicographic.

Rust returns None across kinds. Java compareTo defines a separate class order. String comparison can inspect every shared byte.

**Compared paths** · MutableValue.java:42–52, MutableValueFloat.java:56–62, MutableValueDouble.java:56–62, MutableValueBool.java:57–62, MutableValueStr.java:58–64 and function/mod.rs:390–473,489–512

**Commits** · `951494268`, `c03e0ac35`

- mod.rs L390 (`crates/lucene-search/src/function/mod.rs#L390`) · M76231, M76232, M76234, M76235, M76236, M76237

<a id="qfunctions-qfun-mutable-keys"></a>
## Qfun mutable keys

Rust tags kinds, tests presence, and hashes the payload. Floating equality explicitly rejects NaN and distinguishes signed zero by bits. Java compares with primitive equality but uses bit-sensitive zero hashes.

Hash output differs by design. Rust declares Eq even though NaN comparison is nonreflexive. No downstream grouping behavior inferred.

**Compared paths** · MutableValue.java:56–61, MutableValueFloat.java:49–68, MutableValueDouble.java:49–69, MutableValueInt.java:49–72 and function/mod.rs:299–308,475–485,515–551

**Commits** · `951494268`

- mod.rs L475 (`crates/lucene-search/src/function/mod.rs#L475`) · M76233, M76238, M76239

<a id="qfunctions-qfun-range-float"></a>
## Qfun range float

First bind optional bounds in the requested float width with infinities for missing endpoints. Retain both inclusivity flags for scoring rather than shifting float values.

Parsing is per bound per matcher. Exclusive missing endpoints still use strict comparisons against infinities.

**Compared paths** · FunctionValues.java:228–289, docvalues/DoubleDocValues.java:87–146 and function/mod.rs:602–632

**Commits** · `951494268`

- mod.rs L602 (`crates/lucene-search/src/function/mod.rs#L602`) · M76241, M76242

<a id="qfunctions-qfun-range-integer"></a>
## Qfun range integer

Both normalize to inclusive integer comparisons by incrementing exclusive lower bounds and decrementing exclusive upper bounds only when representable. Missing sides become type extrema.

Constant work once parsed. At the nonadjustable extrema the Java guards are retained.

**Compared paths** · docvalues/IntDocValues.java:82–117, LongDocValues.java:91–126 and function/mod.rs:636–674

**Commits** · `951494268`

- mod.rs L636 (`crates/lucene-search/src/function/mod.rs#L636`) · M76243, M76244

<a id="qfunctions-qfun-range-test"></a>
## Qfun range test

Scalar confirmation rejects missing values before dispatch to the typed getter. Numeric batch helpers compare supplied payloads without virtual reads, decline ordinal matching, and use native widths for comparisons.

Predecoded numeric path assumes presence checked by caller. Ordinal comparisons follow Java float widening.

**Compared paths** · FunctionValues.java:252–289, docvalues/DocTermsIndexDocValues.java:152–159, DoubleDocValues.java:111–145 and function/mod.rs:680–749

**Commits** · `951494268`, `fdcbd8d08`

- mod.rs L680 (`crates/lucene-search/src/function/mod.rs#L680`) · M76245, M76246

<a id="qfunctions-qfun-getters"></a>
## Qfun getters

Base numeric, string, vector and ordinal accessors reject unsupported reads. Boolean dispatches via nonzero integer and cost defaults to 100. Implementations provide document text.

No storage or decoding on unsupported paths. Concrete types override subsets.

**Compared paths** · FunctionValues.java:40–79,106–131 and function/mod.rs:759–831

**Commits** · `951494268`

- mod.rs L759 (`crates/lucene-search/src/function/mod.rs#L759`) · M76247, M76248, M76249, M76250, M76251, M76252, M76253, M76254, M76255, M76256, M76260, M76261, M76262, M76263

<a id="qfunctions-qfun-getters-defaults"></a>
## Qfun getters defaults

Default byte transfer clears the target and fills UTF-8 when strVal exists. Object wraps float. Presence defaults true. Default filler reuses a present float and sets value only.

Transfer proportional to string bytes. The caller must pair a filler with its own mutable type.

**Compared paths** · FunctionValues.java:85–104,151–165 and function/mod.rs:800–845

**Commits** · `951494268`

- mod.rs L800 (`crates/lucene-search/src/function/mod.rs#L800`) · M76257, M76258, M76259, M76264, M76265

<a id="qfunctions-qfun-getters-multi"></a>
## Qfun getters multi

Multi-component getters for byte, short, float, int, long, double and string all reject unsupported access in the base implementation.

These refer to components of one document and are separate from the multi-document batch API.

**Compared paths** · FunctionValues.java:167–196 and function/mod.rs:848–868

**Commits** · `951494268`

- mod.rs L848 (`crates/lucene-search/src/function/mod.rs#L848`) · M76266, M76267, M76268, M76269, M76270, M76271, M76272

<a id="qfunctions-qfun-getters-explain"></a>
## Qfun getters explain

Default explanation combines a float read with document text. Default range dispatches to float bound construction, with typed overrides available.

A document description may itself read a value. This default explanation has no independent existence check.

**Compared paths** · FunctionValues.java:198–200,228–247 and function/mod.rs:870–887

**Commits** · `951494268`

- mod.rs L870 (`crates/lucene-search/src/function/mod.rs#L870`) · M76273, M76274

<a id="qfunctions-qfun-value-batches"></a>
## Qfun value batches

Rust loops over corresponding input and output slices in order. Range batches append matching ids and optional raw floats, reading scores only on retained docs. Java exposes these operations one document at a time.

Default loop is linear in batch width and assumes adequate output length, forward ids and reusable destination buffers. Specializations can alter dispatch costs.

**Compared paths** · FunctionValues.java:48–62,206–218,252–289, ValueSourceScorer.java:45–61,85–91 and function/mod.rs:907–965

**Commits** · `fdcbd8d08`

- mod.rs L907 (`crates/lucene-search/src/function/mod.rs#L907`) · M76275, M76276, M76277, M76278

<a id="qfunctions-qfun-leaf"></a>
## Qfun leaf

Search-bound construction validates the ordinal and assembles borrowed postings, points, norms, reader, global stats and effective similarity. Standalone open uses segment defaults. Max doc falls back to the reader.

Constant-size view without a cache or initial score cell. Accessing an unavailable reader is an error.

**Compared paths** · ValueSource.java:43–49, LeafReaderContext.java:23–69, IndexSearcher.java:453–455,492–494 and function/mod.rs:984–1061

**Commits** · `951494268`, `1a6330064`

- mod.rs L984 (`crates/lucene-search/src/function/mod.rs#L984`) · M76279, M76280, M76281, M76282, M76283, M76284, M76285

<a id="qfunctions-qfun-top-leaves"></a>
## Qfun top leaves

TopLevel maps all segments to leaf contexts in ordinal order and initializes empty lazy scale state. Individual lookups return optional views, iteration wraps one leaf at a time.

O(leaves) storage and setup. Searcher-provided norms and stats are borrowed.

**Compared paths** · IndexSearcher.java:453–455,492–494, ScaleFloatFunction.java:61–71 and function/mod.rs:1079–1105

**Commits** · `951494268`, `39d12f5ed`, `daf328d9e`

- mod.rs L1079 (`crates/lucene-search/src/function/mod.rs#L1079`) · M76286, M76287, M76288

<a id="qfunctions-qfun-top-stats"></a>
## Qfun top stats

Rust recomputes saturating sums of physical or live counts across leaves. Exact term frequency in documents uses one dictionary probe per leaf carrying the field, without applying deletion masks.

Java caches composite counts. Live counts require readers. Physical counts may come from explicit leaf metadata.

**Compared paths** · BaseCompositeReader.java:142–166,197–207 and function/mod.rs:1111–1145

**Commits** · `951494268`

- mod.rs L1111 (`crates/lucene-search/src/function/mod.rs#L1111`) · M76289, M76290, M76291

<a id="qfunctions-qfun-context"></a>
## Qfun context

A fresh identity map holds typed weight results under source addresses. Create runs weighting before use. Lookup downcasts shared state, and diagnostics distinguish absent reader-wide state from entry counts.

Expected constant-time keyed access assumes stable live source addresses. Java puts the searcher itself into the context and some sources initialize lazily.

**Compared paths** · ValueSource.java:65–78, QueryValueSource.java:82–86,114–129 and function/mod.rs:1161–1208

**Commits** · `951494268`

- mod.rs L1161 (`crates/lucene-search/src/function/mod.rs#L1161`) · M76292, M76293, M76294, M76295, M76296, M76297, M76298

<a id="qfunctions-qfun-source-walk"></a>
## Qfun source walk

The source trait binds per-leaf values and exposes children to recursive weighting and query extraction. Empty children and no native sort are defaults. Debug uses description and equality checks address then description.

Cost follows visited child references and collected queries. Java defines equality per concrete class. Rendering a composite description may traverse its tree.

**Compared paths** · ValueSource.java:43–77,369–382, ScaleFloatFunction.java:149–150 and function/mod.rs:1221–1289

**Commits** · `951494268`

- mod.rs L1221 (`crates/lucene-search/src/function/mod.rs#L1221`) · M76299, M76301, M76302, M76303, M76304, M76305, M76306, M76307

<a id="qfunctions-qfun-scale-visit"></a>
## Qfun scale visit

Default scan opens a leaf and visits present float values in ascending id order through maxDoc including deleted docs. The Rust callback separates consumption from traversal and permits numeric column overrides.

Linear default visit count. Filtering nonfinite values belongs to the extrema computation.

**Compared paths** · ScaleFloatFunction.java:61–99 and function/mod.rs:1226–1240

**Commits** · `daf328d9e`

- mod.rs L1226 (`crates/lucene-search/src/function/mod.rs#L1226`) · M76300

<a id="qfunctions-qfun-query-stats"></a>
## Qfun query stats

Java prepares a complete query weight. Rust clones extracted clauses into a temporary SHOULD list for reader-wide statistics gathering.

Cost scales with extracted clause trees and individual stats requests. This helper passes segments directly.

**Compared paths** · QueryValueSource.java:82–86 and function/mod.rs:1297–1304, multi_segment.rs:954–1012

**Commits** · `951494268`

- mod.rs L1297 (`crates/lucene-search/src/function/mod.rs#L1297`) · M76308

<a id="qfunctions-qfun-stats-access"></a>
## Qfun stats access

FunctionStats separates source contexts, rewritten double sources and average lengths. Lookups use pointer keys or linear field search, debug reports sizes and equality checks key sets and Arc identity.

Rust-specific auxiliary structure. Emptiness and equality concern the two maps and omit average lengths.

**Compared paths** · ValueSource.java:73–78, QueryValueSource.java:114–129, FunctionScoreQuery.java:109–121 and function/mod.rs:1327–1384

**Commits** · `951494268`, `fc18e364b`, `3fc5f8940`

- mod.rs L1327 (`crates/lucene-search/src/function/mod.rs#L1327`) · M76309, M76310, M76311, M76312, M76313, M76314, M76315

<a id="qfunctions-qfun-query-collection"></a>
## Qfun query collection

Function sources expose scored subqueries and optional minimum-score input. Collector descends Boolean, disjunction, wrapper and extended children, recording sources before their own query walks. Threshold detection builds the list before checking it.

Number of visits counts traversed paths, including repeated references. Minimum score is an extension to the Java model.

**Compared paths** · FunctionScoreQuery.java:109–135, FunctionMatchQuery.java:86–93, QueryValueSource.java:82–86 and function/mod.rs:1404–1413,1434–1482

**Commits** · `075b45115`, `3fc5f8940`, `951494268`

- mod.rs L1404 (`crates/lucene-search/src/function/mod.rs#L1404`) · M76316, M76318, M76319

<a id="qfunctions-qfun-norms"></a>
## Qfun norms

For each requested field Rust sums available term frequencies and document counts across readers, then builds each segment's norm handles using the reader-wide average. Java gets norms from a leaf and averages from collection statistics.

Field and leaf loops multiply. Missing readers and unavailable field stats contribute no handles.

**Compared paths** · BM25Similarity.java:106–109,179, TermQuery.java:156,236 and function/mod.rs:1487–1528

**Commits** · `951494268`, `3fc5f8940`, `ac04e49f8`

- mod.rs L1487 (`crates/lucene-search/src/function/mod.rs#L1487`) · M76320, M76321

<a id="qfunctions-qfun-prepare"></a>
## Qfun prepare

Empty input returns immediately. Otherwise Rust collects fields through query children, sorts and deduplicates them, computes averages and norm views, binds each distinct source by address and retains unchanged sources when rewrite returns None.

Averages are requested both for stored field metadata and norm construction. Field list sorting costs O(F log F) before deduplication. Boolean field traversal omits filters.

**Compared paths** · FunctionQuery.java:67–72, FunctionRangeQuery.java:146–150, FunctionScoreQuery.java:109–121, FunctionMatchQuery.java:86–93 and function/mod.rs:1537–1623

**Commits** · `951494268`, `3fc5f8940`, `fc18e364b`, `daf328d9e`

- mod.rs L1537 (`crates/lucene-search/src/function/mod.rs#L1537`) · M76322, M76323

<a id="qfunctions-qfun-function-query"></a>
## Qfun function query

Wraps one shared function source, exposes it without copying, and uses its description for display. Equality delegates to the source comparison convention.

Rust uses same_source. Java uses concrete source equals. Construction itself does no evaluation.

**Compared paths** · FunctionQuery.java:46–55,172–187 and function/queries.rs:41–61

**Commits** · `951494268`

- queries.rs L41 (`crates/lucene-search/src/function/queries.rs#L41`) · M76325, M76326, M76327, M76328

<a id="qfunctions-qfun-range-query"></a>
## Qfun range query

Stores optional endpoint strings and inclusivity verbatim. Display uses matching brackets and stars for absent bounds. Equality compares the flags, source and both stored strings.

Rust owns copied strings and uses same_source. Numeric parsing and typed comparison occur later.

**Compared paths** · FunctionRangeQuery.java:55–129 and function/queries.rs:83–122

**Commits** · `951494268`

- queries.rs L83 (`crates/lucene-search/src/function/queries.rs#L83`) · M76329, M76330, M76331

<a id="qfunctions-qfun-range-scorer"></a>
## Qfun range scorer

Range construction builds one matcher while unrestricted construction omits it. All-doc confirmation costs zero, otherwise five plus values cost. Raw float scores map NaN and negative infinity to negative maximum finite float.

All-doc approximation may require maxDoc confirmations. This scorer's treatment of negative scores differs from FunctionQuery's separate scoring rule.

**Compared paths** · FunctionValues.java:206–218, ValueSourceScorer.java:45–62,84–109 and function/queries.rs:148–210

**Commits** · `951494268`, `fdcbd8d08`

- queries.rs L148 (`crates/lucene-search/src/function/queries.rs#L148`) · M76332, M76333, M76334, M76335, M76336

<a id="qfunctions-qfun-match-query"></a>
## Qfun match query

Default constructor supplies cost 100. Explicit cost is retained for two-phase matching but omitted from equality and display. Rust pairs source equality key with predicate Arc identity.

Java predicates use their own equals, often identity for lambdas. Description alone does not identify the predicate.

**Compared paths** · FunctionMatchQuery.java:50–78,117–129 and function/queries.rs:235–264

**Commits** · `951494268`, `9622ab516`

- queries.rs L235 (`crates/lucene-search/src/function/queries.rs#L235`) · M76337, M76338, M76339, M76340

<a id="qfunctions-qfun-score-query"></a>
## Qfun score query

Construction boxes the input query, shares its source and exposes both. Rust equality compares query, source key and optional threshold bits, while description renders the wrapped query and source.

Minimum-score configuration is a Rust extension and is omitted from display. No leaf scoring takes place yet.

**Compared paths** · FunctionScoreQuery.java:55–72,138–154 and function/queries.rs:283–307,339–354

**Commits** · `951494268`, `c49f72709`, `3fc5f8940`

- queries.rs L283 (`crates/lucene-search/src/function/queries.rs#L283`) · M76341, M76342, M76343, M76344, M76347, M76348

<a id="qfunctions-qfun-boost-factory"></a>
## Qfun boost factory

Both factories create a multiplicative wrapper. Query boosting adds a query-backed values source and constant factor to the wrapper. Value boosting wraps the supplied source directly.

Constant number of extra wrapper nodes. Actual scorer requirements are determined at binding.

**Compared paths** · FunctionScoreQuery.java:84–106 and function/queries.rs:311–334

**Commits** · `951494268`

- queries.rs L311 (`crates/lucene-search/src/function/queries.rs#L311`) · M76345, M76346

<a id="qfunctions-qfun-default-double"></a>
## Qfun default double

Scalar advance records child presence but exposes a value everywhere. Batch path inherits child capability and fills each absent value and presence flag in place.

Linear additional pass over batch length with no full-leaf storage.

**Compared paths** · DoubleValues.java:36–52 and function/queries.rs:366–398

**Commits** · `951494268`, `0bd17818a`

- queries.rs L366 (`crates/lucene-search/src/function/queries.rs#L366`) · M76349, M76350, M76351, M76352

<a id="qfunctions-qfun-multiply"></a>
## Qfun multiply

Advance targets the boost and value reads multiply the current score by its double factor. Batch evaluation requires both child capabilities, reads both series and substitutes factor one for absent boosts.

Scratch score values and flags grow with batch length. Score cursor is expected to correspond to the current document.

**Compared paths** · FunctionScoreQuery.java:282–295 and function/queries.rs:416–446

**Commits** · `951494268`, `fdcbd8d08`

- queries.rs L416 (`crates/lucene-search/src/function/queries.rs#L416`) · M76353, M76354, M76355, M76356

<a id="qfunctions-qfun-multiply-source"></a>
## Qfun multiply source

Rust binds the supplied score cursor to the multiplier and opens the factor separately with no score argument. Both set missing factor to one. Rewrite, cacheability, query extraction and searcher requirement follow the factor.

Java passes the scorer to both inputs. Source binding precedes the decision to use batches.

**Compared paths** · FunctionScoreQuery.java:282–313,338–345 and function/queries.rs:450–489

**Commits** · `951494268`, `fdcbd8d08`

- queries.rs L450 (`crates/lucene-search/src/function/queries.rs#L450`) · M76357, M76358, M76359, M76360, M76361, M76362, M76363

<a id="qfunctions-qfun-multiply-explain"></a>
## Qfun multiply explain

Unmatched scores and absent boosts preserve the score explanation. A matching boost creates a double product with both details.

Rust clones the score explanation tree, so work includes the size of the copied detail tree.

**Compared paths** · FunctionScoreQuery.java:316–330 and function/queries.rs:492–511

**Commits** · `951494268`

- queries.rs L492 (`crates/lucene-search/src/function/queries.rs#L492`) · M76364

<a id="qfunctions-qfun-query-factor"></a>
## Qfun query factor

Query-backed factor returns child match presence and a fixed double boost. The batch version advances the child once per doc and writes the factor and presence without reading its scores.

Cost depends on the secondary query's advances. Defaulting absent values occurs in the enclosing adapter.

**Compared paths** · FunctionScoreQuery.java:358–374 and function/queries.rs:528–553

**Commits** · `951494268`, `0bd17818a`

- queries.rs L528 (`crates/lucene-search/src/function/queries.rs#L528`) · M76365, M76366, M76367, M76368

<a id="qfunctions-qfun-query-factor-source"></a>
## Qfun query factor source

Both open an independent query source without scores and supply factor one on misses. Rust forwards source requirements, cacheability and query enumeration and rebuilds only after child rewrite. Explanation preserves a miss and labels a matched factor.

Query description includes the formatted boost. Underlying query evaluation and explanations can dominate the constant-size wrapper.

**Compared paths** · FunctionScoreQuery.java:353–417 and function/queries.rs:557–616

**Commits** · `951494268`

- queries.rs L557 (`crates/lucene-search/src/function/queries.rs#L557`) · M76369, M76370, M76371, M76372, M76373, M76374, M76375, M76376

<a id="qfunctions-qfun-score-view"></a>
## Qfun score view

An unpositioned score view starts at −1 with zero and optional score input. The fixed variant primes both document ids and the supplied score for an explanation.

Constant state per view. Subsequent score reads are outside this constructor group.

**Compared paths** · ValueSource.java:80–108 and function/queries.rs:634–650

**Commits** · `951494268`

- queries.rs L634 (`crates/lucene-search/src/function/queries.rs#L634`) · M76377, M76378

