# Query builder, cache and parser

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qbuilder-builder_config"></a>
## Builder config

Rust borrows its analyzer and exposes the same switches. Graph and position increments default on. Multi-term synonym phrases default off.

Constant time access. The caller controls analyzer lifetime.

**Compared paths** · query_builder.rs:48–98, QueryBuilder.java:59–80,180–225,267–277

**Commits** · `902ef1c09`

- query_builder.rs L48 (`crates/lucene-search/src/query_builder.rs#L48`) · M79136, M79137, M79138, M79139, M79140, M79141, M79142, M79143, M79144

<a id="qbuilder-builder_public_modes"></a>
## Builder public modes

Boolean text defaults to SHOULD and rejects operators outside MUST and SHOULD. Quoted text uses MUST and passes zero or explicit slop to field analysis.

Common dispatch precedes analyzer-dependent choice of query shape.

**Compared paths** · query_builder.rs:104–146, QueryBuilder.java:92–135

**Commits** · `902ef1c09`

- query_builder.rs L104 (`crates/lucene-search/src/query_builder.rs#L104`) · M79145, M79146, M79147, M79148

<a id="qbuilder-builder_minimum"></a>
## Builder minimum

The fraction must be in [0,1] and not NaN. One uses MUST, otherwise the truncated product with clause count sets the Boolean minimum. Rust edits the owned query, Java rebuilds it.

Single non-Boolean outputs pass through unchanged.

**Compared paths** · query_builder.rs:154–179, QueryBuilder.java:146–172

**Commits** · `902ef1c09`

- query_builder.rs L154 (`crates/lucene-search/src/query_builder.rs#L154`) · M79149

<a id="qbuilder-builder_route"></a>
## Builder route

Analyzer setup and cleanup surround cached token analysis. Token count, summed increments, stacking and enabled long edges select absence, term, graph, positional, synonym or Boolean construction.

Initial pass retains the token attributes. Downstream graph paths have separate costs.

**Compared paths** · query_builder.rs:183–262, QueryBuilder.java:244–258,289–367

**Commits** · `902ef1c09`

- query_builder.rs L183 (`crates/lucene-search/src/query_builder.rs#L183`) · M79150, M79151

<a id="qbuilder-builder_token_groups"></a>
## Builder token groups

A positive increment flushes the previous group into the occurrence bucket. One term uses a leaf, alternatives use synonym construction. Term bytes are owned, with unit token boosts in this attribute model.

Java can consume non-unit BoostAttribute. This path builds clauses before any searcher rewrite.

**Compared paths** · query_builder.rs:12–16,265–316,494–516, QueryBuilder.java:372–433,603–608,638–643

**Commits** · `902ef1c09`

- query_builder.rs L265 (`crates/lucene-search/src/query_builder.rs#L265`) · M79152, M79153, M79154, M79155, M79167, M79168, M79169

<a id="qbuilder-builder_phrases"></a>
## Builder phrases

Slop is forwarded. Plain phrases advance by actual increments or successive positions. Multi-phrases retain zero-increment siblings as alternatives and close the last group explicitly.

The positional work scales with emitted tokens. Java can multiply plain phrase boosts from analysis.

**Compared paths** · query_builder.rs:319–365, QueryBuilder.java:437–496

**Commits** · `902ef1c09`

- query_builder.rs L319 (`crates/lucene-search/src/query_builder.rs#L319`) · M79156, M79157

<a id="qbuilder-builder_graph_boolean"></a>
## Builder graph boolean

Articulation points partition the graph. Side paths become MUST analyses with optional automatic phrasing, then alternatives are flattened under SHOULD with singleton unwrapping. Other states project outgoing terms.

Path count depends on graph topology. Compare direct vector extension to Java builder insertion separately from search-time checks.

**Compared paths** · query_builder.rs:370–413,519–528, QueryBuilder.java:504–562,618–627, BooleanQuery.java:74–86

**Commits** · `902ef1c09`

- query_builder.rs L370 (`crates/lucene-search/src/query_builder.rs#L370`) · M79158, M79170

<a id="qbuilder-builder_graph_phrase"></a>
## Builder graph phrase

Quoted analysis enumerates complete paths and forwards slop into each nonempty path before assembling SHOULD clauses. Rust receives owned streams, Java consumes an iterator.

Account for every path token as well as resulting clauses. Construction and execution are separate phases.

**Compared paths** · query_builder.rs:417–434, graph_finite_strings.rs:107–128, QueryBuilder.java:566–582, GraphTokenStreamFiniteStrings.java:132–156

**Commits** · `902ef1c09`

- query_builder.rs L417 (`crates/lucene-search/src/query_builder.rs#L417`) · M79159

<a id="qbuilder-builder_cached_stream"></a>
## Builder cached stream

After reset each increment captures attributes and end finalizes the stream. Replay stores an index into the borrowed slice, restores attributes by clone, permits mutation and rewinds on reset.

No conditional root on the replay adapter. Cost includes attribute payloads per pass.

**Compared paths** · query_builder.rs:438–490, CachingTokenFilter.java:56–100, QueryBuilder.java:298–334

**Commits** · `902ef1c09`, `aafa2d3d0`

- query_builder.rs L438 (`crates/lucene-search/src/query_builder.rs#L438`) · M79160, M79161, M79162, M79163, M79164, M79165, M79166

<a id="qbuilder-builder_text"></a>
## Builder text

Absence prints null. Valid UTF-8 is retained and invalid bytes use spaced unpadded lowercase hexadecimal. A small integral boost gains a decimal suffix.

Other float rendering uses Rust formatting. This compares display, not the matcher.

**Compared paths** · query_builder.rs:533–567, Term.java:100–122, BytesRef.java:145–161, BoostQuery.java:110–117

**Commits** · `902ef1c09`, `ac04e49f8`

- query_builder.rs L533 (`crates/lucene-search/src/query_builder.rs#L533`) · M79171, M79172, M79173

<a id="qbuilder-builder_render"></a>
## Builder render

Recursive rendering handles field elision, Boolean occurrence prefixes and minima, boosts, synonym lists and phrase holes or alternatives. Phrase scratch includes space for position gaps.

Builder output is the primary scope. Other clauses can delegate or use debug text.

**Compared paths** · query_builder.rs:569–709, BooleanQuery.java:680–730, PhraseQuery.java:564–610, MultiPhraseQuery.java:319–361, SynonymQuery.java:131–153

**Commits** · `902ef1c09`

- query_builder.rs L569 (`crates/lucene-search/src/query_builder.rs#L569`) · M79174

<a id="qbuilder-builder_options_spec"></a>
## Builder options spec

The standard analyzer fixture specifies empty, term, Boolean, phrase, minimum and invalid-operator expectations along with configuration and analyzer identity round trips.

Static test intent only. It does not measure graph enumeration.

**Compared paths** · query_builder.rs:715–780, QueryBuilder.java:59–172,180–225,267–277

**Commits** · `902ef1c09`

- query_builder.rs L715 (`crates/lucene-search/src/query_builder.rs#L715`) · M79175, M79176, M79177

<a id="qbuilder-builder_display_spec"></a>
## Builder display spec

Examples distinguish malformed bytes from a valid replacement character, then check boosts, synonym order, filters, negative subgroups, position gaps and alternatives.

Assertions concern labels and construction, not scored hits.

**Compared paths** · query_builder.rs:783–845, Term.java:108–122, MultiPhraseQuery.java:319–361, PhraseQuery.java:564–610

**Commits** · `902ef1c09`, `ac04e49f8`

- query_builder.rs L783 (`crates/lucene-search/src/query_builder.rs#L783`) · M79178, M79179

<a id="qbuilder-cache_lookup_spec"></a>
## Cache lookup spec

Bitset helpers prepare expected sets and collect iteration results. Examples probe miss and hit counters, one computation, Arc identity, distinct segment and query keys and value-equivalent term keys.

Raw cache operations bypass admission policy. Fixed-size examples give no contention evidence.

**Compared paths** · query_cache/tests.rs:12–123,338–363, query_cache.rs:217–259, LRUQueryCache.java:293–344

**Commits** · `243baf4b8`, `eb76a889c`, `cf85e49ba`

- tests.rs L12 (`crates/lucene-search/src/query_cache/tests.rs#L12`) · M79180, M79181, M79182, M79183, M79184, M79185, M79186, M79187, M79195

<a id="qbuilder-cache_eviction_spec"></a>
## Cache eviction spec

Touching one of two entries protects it, while insertion alone should evict oldest first. Zero capacity, one entry and empty eviction cover boundary behavior.

The checks exercise segment-query entry counts. Java evicts by query across leaf caches.

**Compared paths** · query_cache/tests.rs:126–222,265–281,300–335, query_cache.rs:304–348, LRUQueryCache.java:284–291,346–371

**Commits** · `243baf4b8`, `7e3675b40`, `cf85e49ba`

- tests.rs L126 (`crates/lucene-search/src/query_cache/tests.rs#L126`) · M79188, M79189, M79191, M79193, M79194

<a id="qbuilder-cache_removal_spec"></a>
## Cache removal spec

Targeted invalidation keeps the other segment live. Global clearing resets bytes and entries. Failed population should keep no value and a later retry should compute again.

Explicit Rust segment keys substitute for core lifecycle callbacks.

**Compared paths** · query_cache/tests.rs:225–262,284–297,369–385, query_cache.rs:217–259,351–390, LRUQueryCache.java:374–426,545–554

**Commits** · `243baf4b8`, `eb76a889c`, `cf85e49ba`

- tests.rs L225 (`crates/lucene-search/src/query_cache/tests.rs#L225`) · M79190, M79192, M79196

<a id="qbuilder-cache_budget_spec"></a>
## Cache budget spec

Three dense insertions under a two-set budget exercise byte-based eviction before the count cap. Removal is checked through segment, exact and repeated removal, plus an oversized insert immediately evicted.

These checks track the cache charge, not total process or transient memory.

**Compared paths** · query_cache/tests.rs:393–464, query_cache.rs:304–390, LRUQueryCache.java:229–290,346–426

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L393 (`crates/lucene-search/src/query_cache/tests.rs#L393`) · M79197, M79198, M79199

<a id="qbuilder-cache_density_spec"></a>
## Cache density spec

Fifty spaced IDs among one million are expected to survive Roaring conversion exactly, with a charge below one twentieth of a full bitmap.

The test supplies a full bitmap. Java chooses a collector from predicted scorer cost.

**Compared paths** · query_cache/tests.rs:470–485, LRUQueryCache.java:526–533,556–632

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L470 (`crates/lucene-search/src/query_cache/tests.rs#L470`) · M79200

<a id="qbuilder-cache_shape_spec"></a>
## Cache shape spec

Synthetic cost flags model thresholds of two, four and five uses. Term queries should stay untracked. The window displaces old hashes and Rust gives a zero requested window one effective slot.

Synthetic categories bypass Java runtime class detection. No hash collision experiment.

**Compared paths** · query_cache/tests.rs:500–580,683–700, query_cache.rs:416–542, UsageTrackingQueryCachingPolicy.java:33–85,104–182

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L500 (`crates/lucene-search/src/query_cache/tests.rs#L500`) · M79201, M79202, M79203, M79204, M79205, M79206, M79210

<a id="qbuilder-cache_admission_spec"></a>
## Cache admission spec

The fifth ordinary use should store and the sixth reuse. One explicit observation across twenty leaves should stay one. Repeated term lookups under the policy should never store.

Rust fixtures call on_use themselves. Java guards one observation on the weight.

**Compared paths** · query_cache/tests.rs:586–671, query_cache.rs:261–301, LRUQueryCache.java:798–860, UsageTrackingQueryCachingPolicy.java:122–182

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L586 (`crates/lucene-search/src/query_cache/tests.rs#L586`) · M79207, M79208, M79209

<a id="qbuilder-cache_leaf_size_spec"></a>
## Cache leaf size spec

The fixture specifies a floor at ten thousand and requires twice leaf size strictly above the integer average. The zero-leaf input is rejected.

Examples cover ordinary sizes only.

**Compared paths** · query_cache/tests.rs:707–746, query_cache.rs:557–570, LRUQueryCache.java:175–198

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L707 (`crates/lucene-search/src/query_cache/tests.rs#L707`) · M79211

<a id="qbuilder-cache_fixture_helpers"></a>
## Cache fixture helpers

Fixture setup reads metadata, ID, suffix, field information and block tree streams. Collector adapters compare direct term results with cached calls controlling postings availability and live masks.

Rust fixture infrastructure uses a direct term cache, outside normal Java policy eligibility.

**Compared paths** · query_cache/tests.rs:767–879, query_cache.rs:620–669, LRUQueryCache.java:526–554,798–885

**Commits** · `ff285ba73`, `eb76a889c`, `cf85e49ba`

- tests.rs L767 (`crates/lucene-search/src/query_cache/tests.rs#L767`) · M79212, M79213, M79214, M79215, M79216

<a id="qbuilder-cache_fixture_bounds"></a>
## Cache fixture bounds

The three-document fixture specifies a typed error with no insertion for an undersized document limit and suppresses uncovered IDs with a short live mask.

Invalid caller sizes are Rust helper boundary cases. Java takes dimensions from the reader.

**Compared paths** · query_cache/tests.rs:889–942, query_cache.rs:620–669, LRUQueryCache.java:545–554, IndexSearcher.java:859–860

**Commits** · `b6f54d6a1`, `cf85e49ba`

- tests.rs L889 (`crates/lucene-search/src/query_cache/tests.rs#L889`) · M79217, M79218

<a id="qbuilder-cache_fixture_keys"></a>
## Cache fixture keys

Withholding doc input distinguishes actual reuse from a fresh postings read. Changing term, segment or explicitly invalidating should require input again. Supplying it should recover direct results.

Tests use two names over the same fixture to isolate key behavior.

**Compared paths** · query_cache/tests.rs:945–1077, query_cache.rs:620–669, LRUQueryCache.java:293–344,374–392

**Commits** · `ff285ba73`, `cf85e49ba`

- tests.rs L945 (`crates/lucene-search/src/query_cache/tests.rs#L945`) · M79219, M79220, M79221, M79222

<a id="qbuilder-cache_fixture_deletions"></a>
## Cache fixture deletions

A repeated hit without postings input masks one previously matching ID while retaining one cache entry. This specifies deletion-independent membership with collection-time filtering.

The test changes an explicit live mask, without opening a new reader.

**Compared paths** · query_cache/tests.rs:1087–1117, query_cache.rs:620–669, LRUQueryCache.java:556–632, IndexSearcher.java:859–860

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L1087 (`crates/lucene-search/src/query_cache/tests.rs#L1087`) · M79223

<a id="qbuilder-parser_normalization_spec"></a>
## Parser normalization spec

Standard analysis examples keep wildcard escapes, normalize other literals and fields, derive fuzzy edits from normalized input and retain an interior stopword gap. One surviving quoted token should remain a term.

This tests the minimal search parser, separate from the classic parser crate.

**Compared paths** · query_parser/tests.rs:6–28, QueryParserBase.java:439–463,648–683,751–784,822–833

**Commits** · `811a86c97`

- tests.rs L6 (`crates/lucene-search/src/query_parser/tests.rs#L6`) · M79260

<a id="qbuilder-parser_depth_spec"></a>
## Parser depth spec

On a thread requesting a 64 MiB stack the test expects depth 128 to work and 129 or 200000 to produce TooDeep at the limit.

The cap is Rust-specific. The test does not establish minimum stack size.

**Compared paths** · query_parser/tests.rs:31–54, query_parser.rs:508,976–997, QueryParser.jj:264–315

**Commits** · `db6423472`, `cf85e49ba`

- tests.rs L31 (`crates/lucene-search/src/query_parser/tests.rs#L31`) · M79261

<a id="qbuilder-parser_fields_spec"></a>
## Parser fields spec

Shape helpers compare term leaves and SHOULD groups. A bare term spans both fields, an explicit field stays local, and AND combines the per-term disjunctions. Group members expand once.

These are two-field examples. No graph analysis is exercised.

**Compared paths** · query_parser/tests.rs:58–121,186–198, MultiFieldQueryParser.java:144–229,307–316

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L58 (`crates/lucene-search/src/query_parser/tests.rs#L58`) · M79262, M79263, M79264, M79265, M79266, M79267, M79270

<a id="qbuilder-parser_boost_fields_spec"></a>
## Parser boost fields spec

Assertions inspect unit and non-unit boosts on two field alternatives, fan-out for prefix, wildcard, phrase and range atoms, and a text boost on each leaf. A single unweighted field is compared to the basic parser.

The numeric range dialect is local to Rust. Single-field comparison uses the unweighted API.

**Compared paths** · query_parser/tests.rs:124–183,201–221, MultiFieldQueryParser.java:83–105,144–208,238–302, QueryParserBase.java:837–855

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L124 (`crates/lucene-search/src/query_parser/tests.rs#L124`) · M79268, M79269, M79271, M79272

<a id="qbuilder-parser_fields_input_spec"></a>
## Parser fields input spec

Empty field lists, whitespace and malformed boosts should error. Standard analysis gives matching text on both fields while keyword analysis of title preserves case independently.

Checks cover one input token per field.

**Compared paths** · query_parser/tests.rs:224–257,625–644, MultiFieldQueryParser.java:144–208

**Commits** · `eb76a889c`, `cf85e49ba`, `811a86c97`

- tests.rs L224 (`crates/lucene-search/src/query_parser/tests.rs#L224`) · M79273, M79274, M79275, M79308

<a id="qbuilder-parser_operator_spec"></a>
## Parser operator spec

Fixtures compare AND, OR and NOT with their symbolic forms, prohibit promotion of a negative predecessor, and specify adjacency under default AND. The explicit-plus then OR example actually asserts two SHOULD clauses.

The checks inspect occurrence buckets, not executed queries.

**Compared paths** · query_parser/tests.rs:260–373, QueryParserBase.java:365–408, QueryParser.jj:232–254

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L260 (`crates/lucene-search/src/query_parser/tests.rs#L260`) · M79276, M79277, M79278, M79279, M79280, M79281, M79282, M79283

<a id="qbuilder-parser_operator_tokens_spec"></a>
## Parser operator tokens spec

Keyword prefixes and lowercase text stay terms. A nested AND remains inside the outer OR. Trailing AND errors and the Rust test expects leading AND as a term.

Treat the leading-operator expectation as local grammar. Java separately tokenizes AND before TERM.

**Compared paths** · query_parser/tests.rs:376–425, QueryParser.jj:183–212,264–315

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L376 (`crates/lucene-search/src/query_parser/tests.rs#L376`) · M79284, M79285, M79286, M79287

<a id="qbuilder-parser_suffix_spec"></a>
## Parser suffix spec

Examples specify integer, absent and fractional phrase slop, interchangeable boost and tilde order for phrase or fuzzy text, prefix and wildcard precedence and rejection of group tilde.

These examples use ordinary decimal values.

**Compared paths** · query_parser/tests.rs:430–503, QueryParser.jj:316–373, QueryParserBase.java:759–784,810–855

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L430 (`crates/lucene-search/src/query_parser/tests.rs#L430`) · M79288, M79289, M79290, M79291, M79292, M79293, M79294

<a id="qbuilder-parser_basics_spec"></a>
## Parser basics spec

Assertions cover default, explicit and missing fields, quoted text, three occurrence types, nested Boolean groups and wrapping either a term or group in a boost.

These examples construct clauses without an analyzer.

**Compared paths** · query_parser/tests.rs:506–553,659–709, QueryParser.jj:264–315, QueryParserBase.java:365–408,822–855

**Commits** · `accc6fb44`, `cf85e49ba`

- tests.rs L506 (`crates/lucene-search/src/query_parser/tests.rs#L506`) · M79295, M79296, M79297, M79298, M79299, M79300, M79311, M79312, M79313, M79314

<a id="qbuilder-parser_patterns_spec"></a>
## Parser patterns spec

Question marks and interior stars select wildcard while a lone trailing star selects prefix. Escaped stars alone are literals. Mixed cases compare positive and negative byte matches through the wildcard resolver.

Tests use ASCII patterns and finite examples, without enumerating indexed terms.

**Compared paths** · query_parser/tests.rs:556–571,712–765, QueryParserBase.java:648–683,733–738,759–784, WildcardQuery.java:84–124

**Commits** · `accc6fb44`, `cf85e49ba`

- tests.rs L556 (`crates/lucene-search/src/query_parser/tests.rs#L556`) · M79301, M79302, M79303, M79315, M79316, M79317

<a id="qbuilder-parser_fuzzy_spec"></a>
## Parser fuzzy spec

Default and explicit edits, clamping, fractional similarity and Unicode code-point counts are represented. The test rejects fractional edit distance above one.

The examples inspect maximum edits, not competitive term selection.

**Compared paths** · query_parser/tests.rs:574–606, QueryParserBase.java:548–553,810–818, FuzzyQuery.java:261–271

**Commits** · `accc6fb44`, `cf85e49ba`, `811a86c97`

- tests.rs L574 (`crates/lucene-search/src/query_parser/tests.rs#L574`) · M79304, M79305, M79306

<a id="qbuilder-parser_escape_spec"></a>
## Parser escape spec

Examples specify conversion of paired Unicode escapes, malformed-unit errors, a leading wildcard policy and escaped stars. Regexp escapes distinguish a literal slash from other backslash sequences.

Rust validates Unicode scalar values, Java handles UTF-16 units.

**Compared paths** · query_parser/tests.rs:609–622,647–656,1099–1105, QueryParserBase.java:648–656,703–709,759–784,864–925

**Commits** · `accc6fb44`, `cf85e49ba`, `811a86c97`

- tests.rs L609 (`crates/lucene-search/src/query_parser/tests.rs#L609`) · M79307, M79309, M79310, M79359

<a id="qbuilder-parser_incomplete_spec"></a>
## Parser incomplete spec

Each delimiter has an expected error for unclosed input, unmatched close, or a dangling escape in a quoted string or regexp.

The diagnostics are specific Rust variants. No exact Java exception text is assumed.

**Compared paths** · query_parser/tests.rs:768–789,1087–1096, QueryParser.jj:183–220,256–315, QueryParserBase.java:132–151

**Commits** · `accc6fb44`, `cf85e49ba`

- tests.rs L768 (`crates/lucene-search/src/query_parser/tests.rs#L768`) · M79318, M79319, M79320, M79321, M79357, M79358

<a id="qbuilder-parser_numeric_brackets_spec"></a>
## Parser numeric brackets spec

All four bracket combinations use zero and one hundred, with bare and open-ended variants. The extreme-value fixture moves lower MIN and upper MAX inward.

These are Rust numeric point expectations. Java classic carries flags on term ranges.

**Compared paths** · query_parser/tests.rs:792–871, QueryParser.jj:343–363, QueryParserBase.java:466–500,566–584

**Commits** · `97d8acaf6`, `cf85e49ba`

- tests.rs L792 (`crates/lucene-search/src/query_parser/tests.rs#L792`) · M79322, M79323, M79324, M79325, M79326, M79327, M79328

<a id="qbuilder-parser_numeric_input_spec"></a>
## Parser numeric input spec

Positive and negative inclusive bounds, one or two open ends, default field selection and an outer range boost specify legacy point-clause shapes.

Java lexical range construction is only a syntax comparison.

**Compared paths** · query_parser/tests.rs:886–941,994–1003, QueryParser.jj:343–363, QueryParserBase.java:566–584,837–855

**Commits** · `8c7c2c6eb`, `cf85e49ba`

- tests.rs L886 (`crates/lucene-search/src/query_parser/tests.rs#L886`) · M79331, M79332, M79333, M79334, M79335, M79336, M79345

<a id="qbuilder-parser_numeric_errors_spec"></a>
## Parser numeric errors spec

Cases cover invalid delimiters, non-numeric or out-of-domain bounds, omitted endpoints or close, missing default field and absent, partial or lowercase TO.

Some inputs outside this numeric subset are valid Java term ranges.

**Compared paths** · query_parser/tests.rs:874–883,944–991,1075–1078, QueryParser.jj:343–363

**Commits** · `8c7c2c6eb`, `97d8acaf6`, `cf85e49ba`

- tests.rs L874 (`crates/lucene-search/src/query_parser/tests.rs#L874`) · M79329, M79330, M79337, M79338, M79339, M79340, M79341, M79342, M79343, M79344, M79355

<a id="qbuilder-parser_syntax_errors_spec"></a>
## Parser syntax errors spec

Examples distinguish blank input, empty groups, missing field parts, missing modifier targets, trailing escape, and malformed or nonfinite boosts. A parenthesis followed by only spaces expects EmptyQuery.

Rust error categories are not exact Java exception messages.

**Compared paths** · query_parser/tests.rs:1006–1072,1081–1084, QueryParser.jj:256–315, QueryParserBase.java:132–151,837–855

**Commits** · `accc6fb44`, `cf85e49ba`

- tests.rs L1006 (`crates/lucene-search/src/query_parser/tests.rs#L1006`) · M79346, M79347, M79348, M79349, M79350, M79351, M79352, M79353, M79354, M79356

<a id="qbuilder-parser_analyzer_spec"></a>
## Parser analyzer spec

No analyzer preserves literal case. Standard analysis lowercases and drops configured stopwords. Expectations specify an empty Boolean for zero tokens and a phrase for a hyphenated bareword split into several tokens.

The minimal parser explicitly simplifies Java field analysis. Quoted fixtures omit interior gaps here.

**Compared paths** · query_parser/tests.rs:1113–1162,1194–1221, QueryParserBase.java:415–450, QueryBuilder.java:289–367

**Commits** · `603057025`, `cf85e49ba`

- tests.rs L1113 (`crates/lucene-search/src/query_parser/tests.rs#L1113`) · M79360, M79361, M79362, M79363, M79368, M79369

<a id="qbuilder-parser_pattern_normalization_spec"></a>
## Parser pattern normalization spec

Wildcard, prefix, fuzzy and regexp examples expect normalized lowercase text including a regexp containing a stopword.

Asserts constructed patterns only. No term enumeration.

**Compared paths** · query_parser/tests.rs:1165–1191, QueryParserBase.java:648–683,703–709,733–755

**Commits** · `603057025`, `cf85e49ba`, `811a86c97`

- tests.rs L1165 (`crates/lucene-search/src/query_parser/tests.rs#L1165`) · M79364, M79365, M79366, M79367

<a id="qbuilder-parser_numeric_fixture"></a>
## Parser numeric fixture

The fixture flips the sign bit before big-endian encoding of five longs, writes and reopens a single-dimensional point field and specifies the document IDs for exclusive and inclusive 10 to 40 ranges.

Rust test intent only. The Java comparator is the inclusive LongPoint primitive.

**Compared paths** · query_parser/tests.rs:1233–1292, NumericUtils.java:200–205, LongPoint.java:170–175,214–243

**Commits** · `97d8acaf6`, `cf85e49ba`

- tests.rs L1233 (`crates/lucene-search/src/query_parser/tests.rs#L1233`) · M79370, M79371

<a id="qbuilder-legacy_parser_entry"></a>
## Legacy parser entry

The public entry points layer optional analysis, OR by default, operator choice and a leading wildcard switch on one parser. Input is copied into a character vector and blank text fails.

This is the older search helper. The classic port lives in the separate queryparser crate.

**Compared paths** · query_parser.rs:1–17,279–358, QueryParserBase.java:115–151,232–256, QueryParser.jj:256–263

**Commits** · `accc6fb44`, `603057025`, `eb76a889c`, `811a86c97`

- query_parser.rs L279 (`crates/lucene-search/src/query_parser.rs#L279`) · M79372, M79373, M79374, M79375

<a id="qbuilder-legacy_parser_fields"></a>
## Legacy parser fields

The field list is copied with boosts. Bare atoms in multi-field mode are reparsed over the original character span using each additional default field, then assembled as optional alternatives. Non-unit boosts wrap a field clause.

Work scales with fields times text and analyzer cost. The expansion gate checks for more than one field.

**Compared paths** · query_parser.rs:374–433,749–759,800–832, MultiFieldQueryParser.java:83–105,144–208,307–316

**Commits** · `eb76a889c`

- query_parser.rs L374 (`crates/lucene-search/src/query_parser.rs#L374`) · M79376, M79377, M79378, M79391, M79392

<a id="qbuilder-legacy_parser_analysis"></a>
## Legacy parser analysis

The minimal path collects analyzed term strings or one literal and maps zero, one and multiple tokens to empty Boolean, term and phrase respectively. Errors become position-tagged unsupported syntax.

Deliberately simpler than the Java analyzer graph and null-query conventions.

**Compared paths** · query_parser.rs:283–304,439–480, QueryParserBase.java:388–389,415–429, QueryBuilder.java:289–367

**Commits** · `603057025`, `811a86c97`

- query_parser.rs L439 (`crates/lucene-search/src/query_parser.rs#L439`) · M79379, M79380, M79381

<a id="qbuilder-legacy_parser_scanning"></a>
## Legacy parser scanning

The parser indexes Unicode scalar values directly. Peeking and advancing are constant work and whitespace runs are skipped. Field and word scans use separate admission and delimiter predicates.

The cursor counts characters. The scanner implements a subset of JavaCC tokenization.

**Compared paths** · query_parser.rs:511–525,1429–1438, QueryParser.jj:179–218

**Commits** · `accc6fb44`

- query_parser.rs L511 (`crates/lucene-search/src/query_parser.rs#L511`) · M79382, M79383, M79384, M79409, M79410

<a id="qbuilder-legacy_parser_list"></a>
## Legacy parser list

A group enters the list parser with a checked depth and restores depth before propagating errors. An unmodified first child is cloned for singleton return. Longer lists partition into occurrence vectors.

Depth is capped at 128. Include owned subtree sizes in accounting for singleton groups.

**Compared paths** · query_parser.rs:508,537–606,976–997, QueryParser.jj:264–315, QueryParserBase.java:618–626

**Commits** · `accc6fb44`, `eb76a889c`, `db6423472`

- query_parser.rs L537 (`crates/lucene-search/src/query_parser.rs#L537`) · M79385, M79397

<a id="qbuilder-legacy_parser_occurrence"></a>
## Legacy parser occurrence

AND retroactively requires a non-prohibited predecessor. Default AND with explicit OR makes that predecessor optional. The default operator, conjunction and current modifier determine the current occurrence in constant work.

Unlike Java null analyzer output, the helper supplies an actual clause.

**Compared paths** · query_parser.rs:612–662, QueryParserBase.java:365–408

**Commits** · `eb76a889c`

- query_parser.rs L612 (`crates/lucene-search/src/query_parser.rs#L612`) · M79386

<a id="qbuilder-legacy_parser_keywords"></a>
## Legacy parser keywords

Conjunction and modifier scans try punctuation and uppercase words. Keyword matching checks a following delimiter and excludes colon. The cursor moves on success only.

Temporary vectors depend on the short keyword length. Token boundaries follow the local scanner.

**Compared paths** · query_parser.rs:671–743, QueryParser.jj:183–212,232–254

**Commits** · `eb76a889c`

- query_parser.rs L671 (`crates/lucene-search/src/query_parser.rs#L671`) · M79387, M79388, M79389, M79390

<a id="qbuilder-legacy_parser_suffix"></a>
## Legacy parser suffix

A boost and a tilde may occur in either order. The boost must be finite. Phrase slop truncates, prefix and wildcard keep priority, and bare text uses normalized code-point length for fractional edit conversion, capped at two.

A quoted single token retains its marker. Numeric syntax is the helper’s decimal subset.

**Compared paths** · query_parser.rs:836–952, QueryParser.jj:316–373, QueryParserBase.java:548–553,759–855, FuzzyQuery.java:261–271

**Commits** · `eb76a889c`, `811a86c97`

- query_parser.rs L836 (`crates/lucene-search/src/query_parser.rs#L836`) · M79393, M79394, M79395

<a id="qbuilder-legacy_parser_atom"></a>
## Legacy parser atom

Groups and bare ranges dispatch directly. Field scanning tentatively consumes names and escapes and rolls back without a colon. Explicit or default fields direct phrase, regexp, range and word parsing.

Unqualified words can be scanned twice. Java’s grouped field grammar is broader.

**Compared paths** · query_parser.rs:958–974,1000–1024,1147–1171, QueryParser.jj:297–341

**Commits** · `accc6fb44`, `eb76a889c`, `811a86c97`

- query_parser.rs L958 (`crates/lucene-search/src/query_parser.rs#L958`) · M79396, M79398, M79402

<a id="qbuilder-legacy_parser_long_range"></a>
## Legacy parser long range

Bounds accept a signed decimal long or star, with uppercase TO and a whitespace boundary. Rust steps exclusive literals using saturating arithmetic and stores inclusive point bounds. Stars keep the extreme open-end values.

Rust-specific numeric conversion. Java classic normalizes term bounds and preserves inclusive flags.

**Compared paths** · query_parser.rs:1045–1142, QueryParser.jj:343–363, QueryParserBase.java:466–500,566–584, LongPoint.java:214–243

**Commits** · `8c7c2c6eb`, `97d8acaf6`

- query_parser.rs L1045 (`crates/lucene-search/src/query_parser.rs#L1045`) · M79399, M79400, M79401

<a id="qbuilder-legacy_parser_quote"></a>
## Legacy parser quote

Escaped quoted text is analyzed as a whole. A singleton becomes a term. Non-unit increments after the first token build explicit relative positions. Without analysis whitespace splits the text.

This parser emits a phrase for stacked positions. Java also supports multi-phrase construction.

**Compared paths** · query_parser.rs:1173–1220, QueryParserBase.java:439–463,822–833, QueryBuilder.java:437–496

**Commits** · `accc6fb44`, `811a86c97`

- query_parser.rs L1173 (`crates/lucene-search/src/query_parser.rs#L1173`) · M79403

<a id="qbuilder-legacy_parser_patterns"></a>
## Legacy parser patterns

Regexp scanning consumes an escaped slash and keeps other escapes. Field normalization is optional and validates UTF-8. Wildcard normalization processes literal runs separately, copying operators and escaped pairs unchanged.

The number of normalization calls depends on literal runs, independent of index vocabulary.

**Compared paths** · query_parser.rs:1222–1277, QueryParserBase.java:648–683,703–709,733–755

**Commits** · `accc6fb44`, `811a86c97`

- query_parser.rs L1222 (`crates/lucene-search/src/query_parser.rs#L1222`) · M79404, M79405, M79406

<a id="qbuilder-legacy_parser_unicode"></a>
## Legacy parser unicode

Four hexadecimal digits form a UTF-16 unit. A high surrogate requires another escaped low surrogate and the resulting scalar is validated. Invalid sequences fail at the escape’s start.

Bounded lookahead for at most two units. Java stores the individual UTF-16 units.

**Compared paths** · query_parser.rs:1279–1305, QueryParserBase.java:864–935

**Commits** · `811a86c97`

- query_parser.rs L1279 (`crates/lucene-search/src/query_parser.rs#L1279`) · M79407

<a id="qbuilder-legacy_parser_word"></a>
## Legacy parser word

A single scan retains decoded text and a second escaped wildcard representation. Genuine operators decide prefix versus wildcard. Plain input is analyzed and also retained for a possible fuzzy suffix.

Linear text storage before analysis. Leading operators are gated by the caller option.

**Compared paths** · query_parser.rs:1312–1417, QueryParser.jj:183–212,316–341, QueryParserBase.java:648–683,759–784

**Commits** · `accc6fb44`, `eb76a889c`, `811a86c97`

- query_parser.rs L1312 (`crates/lucene-search/src/query_parser.rs#L1312`) · M79408

<a id="qbuilder-visitor_replay_spec"></a>
## Visitor replay spec

A custom visitor accepts f, suppresses guarded g events, retains unguarded terms and leaves, and optionally suppresses the MUST_NOT subtree. The test checks event order and one traversable node child.

Rust visit records replay the callback contract. This does not exercise live search or highlighter scoring.

**Compared paths** · query_visitor/tests.rs:6–65, query_visitor.rs:233–274,556, QueryVisitor.java:39–107

**Commits** · `2170028a2`, `cf85e49ba`

- tests.rs L6 (`crates/lucene-search/src/query_visitor/tests.rs#L6`) · M79411

