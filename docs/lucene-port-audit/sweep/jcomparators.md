# Java numeric, term and vector comparators

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jcomparators-jcmp-wildcard-create"></a>
## Jcmp wildcard create

Java overloads select default determinization limit and blended constant rewrite, compiling at construction. Rust stores owned field and pattern bytes and exposes checked automaton helpers separately.

Compilation and failure timing depend on entry point. The Rust constructor takes ownership or converts arguments.

**Compared paths** · WildcardQuery.java:49–76 and query.rs:41–83, query_visitor.rs:370–391, exec/multi_term.rs:75–86

**Commits** · `a3b24ba31`, `2ce56b67f`

- WildcardQuery.java L49 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L49`) · M21877, M21878, M21879

<a id="jcomparators-jcmp-wildcard-automaton"></a>
## Jcmp wildcard automaton

Java and the Rust visitor build literal, any-character and any-string automata, escape one following code point and accept a trailing escape literally before determinization. Rust execution also has a UTF-8-checked byte glob with candidate DFA and confirmation.

Parsing scales with pattern length. Determinization is state-dependent. Malformed pattern bytes take a lossy path in the visitor.

**Compared paths** · WildcardQuery.java:83–114 and query_visitor.rs:387–409, lucene-codecs/src/wildcard.rs:91–129,184–205

**Commits** · `01ac19e45`, `2ce56b67f`, `2c2c56f54`

- WildcardQuery.java L83 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L83`) · M21880

<a id="jcomparators-jcmp-wildcard-inspect"></a>
## Jcmp wildcard inspect

Java returns its Term and qualifies the printed pattern only for another field. Rust exposes field and pattern separately and qualifies the diagnostic representation.

Rendering scales with pattern length. Matching does not depend on printed form.

**Compared paths** · WildcardQuery.java:117–131 and query.rs:71–83, explain.rs:475

**Commits** · `a3b24ba31`, `eb76a889c`

- WildcardQuery.java L117 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L117`) · M21881, M21882

<a id="jcomparators-jcmp-doc-slots"></a>
## Jcmp doc slots

Java allocates int slots, compares nonnegative global IDs by subtraction and remembers a paging top. Rust uses shared long slots, direction multiplier and optional top, with a distinct Doc leaf key.

Both allocate linearly in capped page size. Ascending primary document order enables early termination.

**Compared paths** · comparators/DocComparator.java:39–68 and top_field.rs:699–701,928–944,1016–1033,1209–1336,1369–1401,3734

**Commits** · `1ee67dcd9`, `dfdea3ca9`

- DocComparator.java L39 (`java/core/src/java/org/apache/lucene/search/comparators/DocComparator.java#L39`) · M21883, M21884, M21885, M21886, M21887

<a id="jcomparators-jcmp-doc-leaf"></a>
## Jcmp doc leaf

Both add leaf base before bottom or top comparisons and slot copies. An enabled competitive iterator starts with all documents and keeps the global paging key for later translation.

Constant work per comparison. The page comparison handles equal document keys separately from iterator bounds.

**Compared paths** · comparators/DocComparator.java:83–99,108–123 and top_field.rs:2106–2114,4045–4054,4062–4078,4103–4214

**Commits** · `1ee67dcd9`, `dfdea3ca9`

- DocComparator.java L83 (`java/core/src/java/org/apache/lucene/search/comparators/DocComparator.java#L83`) · M21888, M21890, M21891, M21892

<a id="jcomparators-jcmp-doc-restrict"></a>
## Jcmp doc restrict

Bottom, scorer setup and threshold transitions update document competition. After threshold, a full queue empties the iterator. Otherwise a paging top discards leaves entirely before it or selects an inclusive local range clamped to current position and zero.

Constant update. Inclusive start permits secondary comparisons. Rust widens segment-end arithmetic.

**Compared paths** · comparators/DocComparator.java:101–106,125–161 and top_field.rs:2116–2145,4045–4054,4217–4221,4250–4278

**Commits** · `dfdea3ca9`

- DocComparator.java L101 (`java/core/src/java/org/apache/lucene/search/comparators/DocComparator.java#L101`) · M21889, M21893, M21894, M21895, M21896

<a id="jcomparators-jcmp-floating-slots"></a>
## Jcmp floating slots

Java stores typed slots, defaults missing to zero and converts missing, bottom and top to sortable longs or ints for bounds. Rust uses comparable signed longs throughout. Eight- and four-byte point decoding reverses the sign-bit flip, sign-extending the latter.

Linear slot storage. Rust's numeric key expects sortable encoding, including supplied missing and paging values.

**Compared paths** · comparators/DoubleComparator.java:35–65,109–117, comparators/FloatComparator.java:35–65,109–117 and top_field.rs:20–29,704–746,897–913,1016–1027,1258–1276,1300–1311,1369–1401,2341–2371

**Commits** · `1ee67dcd9`, `f1e0db0fa`

- DoubleComparator.java L35 (`java/core/src/java/org/apache/lucene/search/comparators/DoubleComparator.java#L35`) · M21897, M21898, M21899, M21900, M21901, M21902, M21910, M21911
- FloatComparator.java L35 (`java/core/src/java/org/apache/lucene/search/comparators/FloatComparator.java#L35`) · M21912, M21913, M21914, M21915, M21916, M21917, M21925, M21926

<a id="jcomparators-jcmp-floating-leaf"></a>
## Jcmp floating leaf

Java decodes long bits as double or narrowed int bits as float, substitutes missing and compares with the corresponding floating compare method. Rust caches the last comparable key for top, bottom and copy. Raw-bit FloatFieldSource and DoubleFieldSource select a values-source comparator.

Single-value raw and sorted-numeric encodings differ. A multivalued key may decode multiple values before selection.

**Compared paths** · comparators/DoubleComparator.java:67–107, comparators/FloatComparator.java:67–107 and top_field.rs:1642–1659,1924–1958,3759–3799,4103–4248, function/valuesource/fields.rs:913–919,1051–1057

**Commits** · `1ee67dcd9`, `951494268`

- DoubleComparator.java L67 (`java/core/src/java/org/apache/lucene/search/comparators/DoubleComparator.java#L67`) · M21903, M21904, M21905, M21906, M21907, M21908, M21909
- FloatComparator.java L67 (`java/core/src/java/org/apache/lucene/search/comparators/FloatComparator.java#L67`) · M21918, M21919, M21920, M21921, M21922, M21923, M21924

<a id="jcomparators-jcmp-integer-slots"></a>
## Jcmp integer slots

Java compares signed int or long slots, stores top and returns boxed values. Missing, bottom and top are used directly or widened to long. Rust holds signed long keys and reverses the sign flip of four- or eight-byte points.

Linear slot storage. Missing defaults to zero. Direction is applied by the collector.

**Compared paths** · comparators/IntComparator.java:35–65,109–117, comparators/LongComparator.java:35–65,109–117 and top_field.rs:704–746,897–913,1016–1027,1258–1276,1300–1311,1369–1401,2341–2371

**Commits** · `1ee67dcd9`

- IntComparator.java L35 (`java/core/src/java/org/apache/lucene/search/comparators/IntComparator.java#L35`) · M21927, M21928, M21929, M21930, M21931, M21932, M21940, M21941
- LongComparator.java L35 (`java/core/src/java/org/apache/lucene/search/comparators/LongComparator.java#L35`) · M21942, M21943, M21944, M21945, M21946, M21947, M21955, M21956

<a id="jcomparators-jcmp-integer-leaf"></a>
## Jcmp integer leaf

Both narrow a present value for int only, substitute missing on absence, compare with top and bottom and retain a copied slot as bottom once full. Rust caches the last read and applies narrowing on dense and general paths.

Column access depends on density and selector. Copy and comparison of the same document can share a cached value.

**Compared paths** · comparators/IntComparator.java:67–107, comparators/LongComparator.java:67–107 and top_field.rs:1642–1659,1924–1958,3759–3799,3992–3998,4103–4248

**Commits** · `1ee67dcd9`, `ad3c1ac9f`

- IntComparator.java L67 (`java/core/src/java/org/apache/lucene/search/comparators/IntComparator.java#L67`) · M21933, M21934, M21935, M21936, M21937, M21938, M21939
- LongComparator.java L67 (`java/core/src/java/org/apache/lucene/search/comparators/LongComparator.java#L67`) · M21948, M21949, M21950, M21951, M21952, M21953, M21954

<a id="jcomparators-jcmp-numeric-options"></a>
## Jcmp numeric options

Java records field, missing key, direction, byte width and flags with abstract conversions for bound values and point bytes. Rust centralizes conversions and derives pruning from sort position, field options and sort count. A lone unpaged sort enables single-sort handling.

Configuration is per key. Paging supplies top separately. Non-primary numeric keys are not competitive leads.

**Compared paths** · comparators/NumericComparator.java:64–95,185–187 and top_field.rs:704–746,897–944,1209–1225,1296–1328,2341–2371

**Commits** · `1ee67dcd9`

- NumericComparator.java L64 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L64`) · M21957, M21958, M21959, M21960, M21961, M21962, M21972, M21973

<a id="jcomparators-jcmp-numeric-open"></a>
## Jcmp numeric open

Both open the value column and prefer points over a doc-values skipper when pruning. Java can discard the leaf builder for index-sort early termination. Rust chooses at leaf open and records early termination separately, excluding nested, sum and several conversion combinations.

Rust accepts selected sorted-numeric columns as well as numeric ones. Correct pruning relies on representative indexed values.

**Compared paths** · comparators/NumericComparator.java:103–131,145–148 and top_field.rs:3754–3805,3877–3950,4042

**Commits** · `1ee67dcd9`, `dfdea3ca9`, `ad8a0d572`

- NumericComparator.java L103 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L103`) · M21963, M21964, M21965, M21966

<a id="jcomparators-jcmp-numeric-events"></a>
## Jcmp numeric events

Both mark full queue at bottom updates, store the copied document as visited and refresh competition at threshold and scorer setup. Rust exposes a mutable leading-key iterator and supplies scorer cost at open.

Per-event bookkeeping is constant before any iterator rebuild. A copy may be much less frequent than a comparison.

**Compared paths** · comparators/NumericComparator.java:150–183,268–270 and top_field.rs:3975–3986,4203–4215,4238–4282

**Commits** · `1ee67dcd9`, `dfdea3ca9`

- NumericComparator.java L150 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L150`) · M21967, M21968, M21969, M21970, M21971, M21980

<a id="jcomparators-jcmp-competitive-base"></a>
## Jcmp competitive base

Java defines missing detection and rebuild hooks, wraps an all-doc iterator and initializes the top bound when supplied. Rust shares a state struct, compares indexed document count with maxDoc and replaces the iterator enum when updating.

The initial all-doc range uses constant state. Actual rebuild storage depends on the selected source.

**Compared paths** · comparators/NumericComparator.java:215–239 and top_field.rs:2221–2254,2399–2431,2552–2561,3905–3935,3951–3985

**Commits** · `1ee67dcd9`, `dfdea3ca9`

- NumericComparator.java L215 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L215`) · M21974, M21975, M21976, M21977, M21978

<a id="jcomparators-jcmp-competitive-bounds"></a>
## Jcmp competitive bounds

Both tighten bottom by one in the pruning direction when ties lose and guard signed limits. Top tightening additionally requires single sort and a full queue. Missing keys must compete against bottom and meet inclusive paging limits.

Java defers skipping while missing competes. Rust may union missing documents with a selective point range, paying for a leaf-wide mask.

**Compared paths** · comparators/NumericComparator.java:277–342 and top_field.rs:2341–2431,2433–2550

**Commits** · `1ee67dcd9`, `ad3c1ac9f`, `e06475fd6`

- NumericComparator.java L277 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L277`) · M21981, M21982, M21983

<a id="jcomparators-jcmp-point-builder"></a>
## Jcmp point builder

Both verify one point dimension and expected byte width, initialize iterator cost using a scorer estimate or maxDoc and detect missing documents from indexed counts. Java lazily keeps the point tree. Rust retains walk scratch for repeated estimates.

Initialization depends on points being present and skipping permitted. Cost guides selectivity rather than result ordering.

**Compared paths** · comparators/NumericComparator.java:354–396,484–489 and top_field.rs:2552–2584,3941–3986

**Commits** · `1ee67dcd9`, `dfdea3ca9`

- NumericComparator.java L354 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L354`) · M21984, M21985, M21986, M21994

<a id="jcomparators-jcmp-point-add"></a>
## Jcmp point add

Java grows a DocIdSetBuilder adder, excludes visited IDs and accepts crossing-cell values only inside inclusive bounds. Rust validates IDs, processes slices directly and promotes from a vector to a reusable bitset near maxDoc divided by 128.

Bulk emission costs scale with IDs in accepted cells. An invalid ID can fail the point walk. Dense storage follows maxDoc.

**Compared paths** · comparators/NumericComparator.java:405–440 and top_field.rs:2563–2576,2688–2740,2756–2815

**Commits** · `1ee67dcd9`, `6e557471f`, `139c10fc9`, `c033a90cb`

- NumericComparator.java L405 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L405`) · M21988, M21989, M21990, M21991, M21992

<a id="jcomparators-jcmp-point-relation"></a>
## Jcmp point relation

Both decode cell extrema, reject separated intervals, accept contained intervals and inspect crossing cells. Rust optionally converts the extrema to the key encoding first.

Two bound conversions and a constant number of comparisons. Safe rejection assumes an order-preserving mapping.

**Compared paths** · comparators/NumericComparator.java:442–459 and top_field.rs:897–913,2688–2694,2742–2755

**Commits** · `1ee67dcd9`, `e443e4f93`

- NumericComparator.java L442 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L442`) · M21993

<a id="jcomparators-jcmp-point-sampling"></a>
## Jcmp point sampling

Both delay adaptation until more than 256 attempts, halve on success and double after the fourth failed attempt since reset, within configured limits. The update gate uses a power-of-two mask.

Sampling reduces repeated rebuild attempts. It can defer a useful narrowing.

**Compared paths** · comparators/NumericComparator.java:491–505 and top_field.rs:1982–1984,2410–2423,2645–2661

**Commits** · `1ee67dcd9`

- NumericComparator.java L491 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L491`) · M21995

<a id="jcomparators-jcmp-dv-skipper"></a>
## Jcmp dv skipper

Both refresh on scorer setup and install a range iterator over skip blocks. Java binds the existing skipper. Rust opens a new cursor over the skip index on replacement, advancing blocks by document and range.

Blocks are a candidate superset. Exact comparator reads still decide admission. Cursor state is distinct from the underlying index.

**Compared paths** · comparators/NumericComparator.java:512–521,528–532 and top_field.rs:2552–2561,3898–3937, top_field/skip_iter.rs:7–15,68–85

**Commits** · `dfdea3ca9`, `766cd4aa9`

- NumericComparator.java L512 (`java/core/src/java/org/apache/lucene/search/comparators/NumericComparator.java#L512`) · M21996, M21997, M21999

<a id="jcomparators-jcmp-ord-slot-state"></a>
## Jcmp ord slot state

Both maintain ordinal, term and reader generation per slot with configurable missing placement and optional top bytes. Rust additionally tracks pending lookups. Primary key pruning and single-sort status follow collector setup.

Slot memory grows with K plus retained term bytes. A missing prior term is a valid paging value.

**Compared paths** · comparators/TermOrdValComparator.java:106–131,164–175 and top_field.rs:979–1001,1209–1238,1301–1322,1369–1401

**Commits** · `b658a5c64`, `15b7bc82c`, `ac15621cb`

- TermOrdValComparator.java L106 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L106`) · M22000, M22001, M22002, M22006, M22007

<a id="jcomparators-jcmp-ord-compare"></a>
## Jcmp ord compare

Both compare ordinals in the same reader generation, otherwise order missing values explicitly and compare term bytes unsigned. Rust compares short byte strings as padded big-endian words with a length tie-break.

Same-generation comparison is constant. Cross-reader comparison can inspect common prefixes.

**Compared paths** · comparators/TermOrdValComparator.java:133–150,177–188 and top_field.rs:1005–1053

**Commits** · `b658a5c64`, `15b7bc82c`

- TermOrdValComparator.java L133 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L133`) · M22003, M22008

<a id="jcomparators-jcmp-ord-open"></a>
## Jcmp ord open

Both advance the reader generation, open sorted values, translate top to an exact ordinal or insertion predecessor, remap an existing bottom and choose between postings, a skipper or no restriction. Rust also supports sorted-set selectors and counts prior-generation slots at open.

Rust generation counting scans the allocated slots for each opened leaf. Dictionary lookup cost depends on segment vocabulary.

**Compared paths** · comparators/TermOrdValComparator.java:153–162,211–284 and top_field.rs:3563–3650,3661–3717,4002–4030

**Commits** · `b658a5c64`, `15b7bc82c`, `ac15621cb`, `dfdea3ca9`

- TermOrdValComparator.java L153 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L153`) · M22004, M22005, M22009

<a id="jcomparators-jcmp-ord-skip-eligibility"></a>
## Jcmp ord skip eligibility

Both use density, paging top and missing placement for skip eligibility. Java also considers single sort with best-ranked missing values, allows dropping the leaf state and exposes an adaptive-disable inspection. Rust selects optional state at open and exposes the iterator through the leading key.

Index-sort early termination is separate. Sparse and dense fields can take different routes even with identical hit order.

**Compared paths** · comparators/TermOrdValComparator.java:286–297,493–510 and top_field.rs:3661–3705,4042,4273–4282, top_field/skip_iter.rs:16–65

**Commits** · `15b7bc82c`, `dfdea3ca9`

- TermOrdValComparator.java L286 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L286`) · M22010, M22019, M22020, M22021

<a id="jcomparators-jcmp-ord-read"></a>
## Jcmp ord read

Both map absent document values to a missing ordinal and compare against top and bottom. For values absent from the leaf dictionary, equality with the insertion predecessor counts as strictly below the external value. Rust caches the document ordinal and reads eligible dense ordinals inline.

Single ordinal comparisons are constant after lookup. Sorted-set selection may require decoding multiple ordinals.

**Compared paths** · comparators/TermOrdValComparator.java:299–305,313–331,384–403 and top_field.rs:2979–2999,3053–3058,3085–3162

**Commits** · `b658a5c64`, `64e7f5178`

- TermOrdValComparator.java L299 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L299`) · M22011, M22013, M22016

<a id="jcomparators-jcmp-ord-copy"></a>
## Jcmp ord copy

Java copies term bytes into reusable slot builders. Rust records generation and ordinal and defers term reads when no old slots remain, gathering pending slots and sorting by ordinal at leaf finish.

Deferral can avoid fetching evicted terms. Finish checks K pending flags and sorts the P pending indices in O(P log P) worst case.

**Compared paths** · comparators/TermOrdValComparator.java:333–349 and top_field.rs:3165–3196,4402–4409

**Commits** · `b658a5c64`, `ac15621cb`

- TermOrdValComparator.java L333 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L333`) · M22014

<a id="jcomparators-jcmp-ord-bottom"></a>
## Jcmp ord bottom

Both reuse a same-reader ordinal or translate a prior reader's term, treating null as missing. An exact dictionary hit refreshes slot generation and ordinal, otherwise the predecessor remains a lower bound. Rust adjusts the count of old slots.

Cross-reader translation includes a term lookup and Rust can clone the bottom bytes. The caller triggers competitive refresh.

**Compared paths** · comparators/TermOrdValComparator.java:351–382 and top_field.rs:3199–3224,4230–4242

**Commits** · `b658a5c64`, `ac15621cb`

- TermOrdValComparator.java L351 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L351`) · M22015

<a id="jcomparators-jcmp-ord-refresh"></a>
## Jcmp ord refresh

Java's scorer assignment is empty. Both refresh once threshold and bottom are present, derive ascending or descending ordinal bounds from top, bottom, density and exactness, and defer while sentinel bounds admit missing documents.

Single-sort equality can be excluded. Java explicitly recognizes a missing bottom when missing sorts first. Competitive range derivation itself is constant.

**Compared paths** · comparators/TermOrdValComparator.java:307–311,405–491 and top_field.rs:3229–3295,4026–4030,4250–4268

**Commits** · `15b7bc82c`, `dfdea3ca9`

- TermOrdValComparator.java L307 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L307`) · M22012, M22017, M22018

<a id="jcomparators-jcmp-ord-state"></a>
## Jcmp ord state

Both initialize competition as all documents. An empty state switches to no documents when an ordinal range is applied. Rust encodes that result as a zero-length document vector.

Constant initial state. A missing field and an indexed field without term data are handled separately.

**Compared paths** · comparators/TermOrdValComparator.java:518–535 and top_field.rs:3330–3338,3651–3669

**Commits** · `15b7bc82c`, `dfdea3ca9`

- TermOrdValComparator.java L518 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L518`) · M22022, M22023, M22024, M22025

<a id="jcomparators-jcmp-ord-union"></a>
## Jcmp ord union

Both advance the minimum posting to the target until all heads are at least there and return exhaustion on an empty heap. Java sums posting costs on request. Rust sums document frequencies when rebuilding and sifts a moved root down.

Each moved head adds logarithmic heap work plus posting advance. Cached cost uses the active range.

**Compared paths** · comparators/TermOrdValComparator.java:551–589 and top_field.rs:2149–2217,3381–3393

**Commits** · `15b7bc82c`, `4769ffd88`

- TermOrdValComparator.java L551 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L551`) · M22026, M22027, M22028, M22029

<a id="jcomparators-jcmp-ord-trim"></a>
## Jcmp ord trim

Both restrict sparse wide ranges initially to documents with values and otherwise open a disjunction, trimming its ordinal ends as bounds narrow. Java caps terms at the smaller of 1024 and its clause limit. Rust uses the fixed cap and moves slice bounds.

Rust's sparse docs-with-values fallback may allocate a leaf-sized bitmap. Rebuild cost depends on remaining legs.

**Compared paths** · comparators/TermOrdValComparator.java:595–620 and top_field.rs:2289–2315,3339–3347,3395–3406

**Commits** · `15b7bc82c`, `2a2f83ab3`

- TermOrdValComparator.java L595 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L595`) · M22030

<a id="jcomparators-jcmp-ord-init"></a>
## Jcmp ord init

Both seek the minimum DV term in the indexed dictionary, walk consecutive terms to the inclusive upper ordinal and organize postings by current document. Rust stores lazy docs-only cursors and orders the initial index vector by head.

One seek plus enumerated terms and heap setup. Matching index and DV term order is a precondition.

**Compared paths** · comparators/TermOrdValComparator.java:627–661 and top_field.rs:2166–2174,3347–3394

**Commits** · `15b7bc82c`

- TermOrdValComparator.java L627 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L627`) · M22031, M22032

<a id="jcomparators-jcmp-ord-adaptive-state"></a>
## Jcmp ord adaptive state

Both begin unrestricted, remember the previous ordinal bounds and avoid replacing disabled or unchanged ranges. Rust transfers adaptive state to a fresh skip cursor when bounds change.

Per-update state is bounded. A replacement restarts the iterator's boundary counter.

**Compared paths** · comparators/TermOrdValComparator.java:680–699 and top_field.rs:3306–3329,3684–3699

**Commits** · `dfdea3ca9`

- TermOrdValComparator.java L680 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L680`) · M22033, M22034

<a id="jcomparators-jcmp-ord-adaptive-walk"></a>
## Jcmp ord adaptive walk

Both monitor level-zero boundary crossings during warmup, commit on an effective skip or disable after sixteen ineffective crossings. Rust disabled mode returns targets below maxDoc and caps at exhaustion. Skip cost is treated as unknown and high.

Boundary crossings drive the decision independently of the number of within-block calls.

**Compared paths** · comparators/TermOrdValComparator.java:715–754 and top_field/skip_iter.rs:24–85, top_field.rs:2037–2047,2083–2089

**Commits** · `dfdea3ca9`, `766cd4aa9`

- TermOrdValComparator.java L715 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L715`) · M22035, M22036, M22037, M22038

<a id="jcomparators-jcmp-ord-adaptive-runs"></a>
## Jcmp ord adaptive runs

Java forwards runs and bitset filling until disabled, then fills the full requested interval. Rust expresses the pass-through through target advancement. The sorted walk requests scorer runs when competition is absent or All.

No parallel run or bulk-bitset API on the Rust adaptive cursor. Cost depends on the consumer's advance pattern.

**Compared paths** · comparators/TermOrdValComparator.java:756–773 and top_field/skip_iter.rs:42–85, top_field.rs:4556–4559, top_field/walk.rs:48–65,190–216

**Commits** · `dfdea3ca9`, `766cd4aa9`

- TermOrdValComparator.java L756 (`java/core/src/java/org/apache/lucene/search/comparators/TermOrdValComparator.java#L756`) · M22039, M22040

<a id="jcomparators-jcmp-replaceable-iter"></a>
## Jcmp replaceable iter

Java swaps a delegate and keeps wrapper position, consulting the delegate before advancing and forwarding cost. Rust replaces the iterator enum and consumers compare current positions or advance at increasing targets. Array-backed sets gallop then binary-search the remaining bracket.

Cost and positioning depend on the active variant. Reacquiring the iterator after collection matters because a bottom update can replace it.

**Compared paths** · comparators/UpdateableDocIdSetIterator.java:33–54 and top_field.rs:1991–2090,2629–2643,4273–4282, top_field/walk.rs:53–62,143–154,280–291

**Commits** · `1ee67dcd9`, `dfdea3ca9`, `766cd4aa9`

- UpdateableDocIdSetIterator.java L33 (`java/core/src/java/org/apache/lucene/search/comparators/UpdateableDocIdSetIterator.java#L33`) · M22041, M22042, M22043, M22044

<a id="jcomparators-jcmp-replaceable-runs"></a>
## Jcmp replaceable runs

Java catches up a replacement before bitset or run operations and uses the default run if the delegate is ahead. Rust consults current competition while advancing through scorer batches, runs or cached bitsets.

The Rust consumer coordinates the positions directly. A narrowed iterator can change which side leads.

**Compared paths** · comparators/UpdateableDocIdSetIterator.java:56–77 and top_field.rs:2023–2090,4556–4559, top_field/walk.rs:173–216, top_field/walk/bits.rs:70–102

**Commits** · `dfdea3ca9`, `766cd4aa9`

- UpdateableDocIdSetIterator.java L56 (`java/core/src/java/org/apache/lucene/search/comparators/UpdateableDocIdSetIterator.java#L56`) · M22045, M22046

<a id="jcomparators-jcmp-knn-manager"></a>
## Jcmp knn manager

Java defines collector creation by limit, strategy and leaf with default optimistic creation absent and support false. Rust binds per-leaf budgets and strategy options in a plan and constructs collectors directly.

The ordinary Rust top-K path assumes optimistic support. These Java defaults govern other managers.

**Compared paths** · knn/KnnCollectorManager.java:38–61 and vector_query.rs:1218–1248,1287–1307,2413–2456,2577–2586

**Commits** · `eb76a889c`, `e795e7001`

- KnnCollectorManager.java L38 (`java/core/src/java/org/apache/lucene/search/knn/KnnCollectorManager.java#L38`) · M22047, M22048, M22049

<a id="jcomparators-jcmp-knn-strategy"></a>
## Jcmp knn strategy

Java requires strategy equality, hashing and a block notification. Rust carries strategy configuration in query and plan data and puts the default no-op block notification on the collector trait.

No independently hashed polymorphic strategy object on this Rust path. Notifications are issued during graph traversal.

**Compared paths** · knn/KnnSearchStrategy.java:33–45 and vector_query.rs:478–532,1234–1257, lucene-codecs/src/hnsw.rs:417–436,1521,1796

**Commits** · `e795e7001`, `eda59257b`

- KnnSearchStrategy.java L33 (`java/core/src/java/org/apache/lucene/search/knn/KnnSearchStrategy.java#L33`) · M22050, M22051, M22052

<a id="jcomparators-jcmp-knn-hnsw"></a>
## Jcmp knn hnsw

Java validates an integer percentage and uses threshold and class for identity with no block action. Rust stores the integer on both vector query types. Both default to zero and compare the passing fraction times 100 strictly below the threshold.

The filtered graph route also requires a usable graph, an accept set and a positive passing count. Exhaustive search need not inspect this threshold.

**Compared paths** · knn/KnnSearchStrategy.java:63–99 and vector_query.rs:481–484,523–526,547–558,591–595,632–634, lucene-codecs/src/hnsw_vectors.rs:1502–1539

**Commits** · `eda59257b`

- KnnSearchStrategy.java L63 (`java/core/src/java/org/apache/lucene/search/knn/KnnSearchStrategy.java#L63`) · M22053, M22054, M22055, M22056, M22057, M22058

<a id="jcomparators-jcmp-knn-seeded"></a>
## Jcmp knn seeded

Java retains an entry iterator, validated count and original strategy, including them in equality and hash and forwarding block notifications. Rust retains ascending ordinals per leaf, uses slice length as count and carries original options and collector separately.

An empty leaf seed list becomes unseeded. Retaining phase-one ordinals costs one i32 per hit and avoids remapping document IDs.

**Compared paths** · knn/KnnSearchStrategy.java:112–170 and vector_query.rs:1338–1356,2567–2604,2630–2643, lucene-codecs/src/hnsw_vectors.rs:1403–1416,1531–1544

**Commits** · `eb76a889c`, `e795e7001`, `eda59257b`

- KnnSearchStrategy.java L112 (`java/core/src/java/org/apache/lucene/search/knn/KnnSearchStrategy.java#L112`) · M22059, M22060, M22061, M22062, M22063, M22064, M22065

<a id="jcomparators-jcmp-knn-patience"></a>
## Jcmp knn patience

Java extends HNSW strategy identity with a collector and calls nextCandidate on block processing. Rust wraps the collector, counts successful offers and updates saturation on each block before forwarding notification. Query equality includes configured patience and saturation threshold.

Constant extra counters per collector. Patience completion and partial results due to other visit limits are tracked separately.

**Compared paths** · knn/KnnSearchStrategy.java:182–200 and vector_query.rs:1299–1325,2742–2764,2785–2807, knn_collectors.rs:215–242,253–284

**Commits** · `e795e7001`

- KnnSearchStrategy.java L182 (`java/core/src/java/org/apache/lucene/search/knn/KnnSearchStrategy.java#L182`) · M22066, M22067, M22068, M22069

<a id="jcomparators-jcmp-knn-multileaf-create"></a>
## Jcmp knn multileaf create

Both default to greediness 0.9 and interval mask 255, validate ranges and allocate a local noncompetitive heap of rounded residual K with minimum one, a K-sized update heap and K scratch floats alongside a shared global heap.

Linear local auxiliary storage. Rust's inclusive-range test also rejects NaN. This decorator is separate from the ordinary optimistic manager.

**Compared paths** · knn/MultiLeafKnnCollector.java:58–92 and knn_collectors.rs:767–827

**Commits** · `e795e7001`

- MultiLeafKnnCollector.java L58 (`java/core/src/java/org/apache/lucene/search/knn/MultiLeafKnnCollector.java#L58`) · M22070, M22071

<a id="jcomparators-jcmp-knn-multileaf-offer"></a>
## Jcmp knn multileaf offer

Both feed the local collector and two heaps, synchronize at first K or subsequent visited-count mask boundaries and poll pending similarities into ascending scratch before a shared offer. Either local or global updates report success.

Local heap work is logarithmic in capacity. A synchronization drains up to K entries and touches shared state.

**Compared paths** · knn/MultiLeafKnnCollector.java:94–123 and knn_collectors.rs:850–870

**Commits** · `e795e7001`

- MultiLeafKnnCollector.java L94 (`java/core/src/java/org/apache/lucene/search/knn/MultiLeafKnnCollector.java#L94`) · M22072

<a id="jcomparators-jcmp-knn-multileaf-min"></a>
## Jcmp knn multileaf min

Both expose negative infinity before K local hits, then the maximum of the delegate floor and the lesser of noncompetitive and cached global minima. Java formats the delegate while Rust derives Debug for the structure.

Constant threshold lookup. The shared minimum is cached between synchronization points.

**Compared paths** · knn/MultiLeafKnnCollector.java:125–138 and knn_collectors.rs:770–780,829–831,871–878

**Commits** · `e795e7001`

- MultiLeafKnnCollector.java L125 (`java/core/src/java/org/apache/lucene/search/knn/MultiLeafKnnCollector.java#L125`) · M22073, M22074

<a id="jcomparators-jcmp-knn-top-manager"></a>
## Jcmp knn top manager

Java supplies stored K or an explicit optimistic K and advertises optimistic support. Rust uses proportional first-pass sizing and full-K reentry for strong leaves on a complete nonempty multileaf search, retaining original visitation options.

The Rust ef_search option can widen collector capacity. A final live-document check follows merging, separate from graph traversal.

**Compared paths** · knn/TopKnnCollectorManager.java:32–58, AbstractKnnVectorQuery.java:105–153 and vector_query.rs:112–127,1297–1305,2413–2456,2493–2526,2575–2613

**Commits** · `eb76a889c`, `e795e7001`, `0f0aa1e0c`

- TopKnnCollectorManager.java L32 (`java/core/src/java/org/apache/lucene/search/knn/TopKnnCollectorManager.java#L32`) · M22075, M22076, M22077, M22078

<a id="jcomparators-jcmp-aftereffect-base"></a>
## Jcmp aftereffect base

Java's empty superclass constructor supplies no state. Rust represents built-in Bernoulli and Laplace alternatives as stateless enum variants and dispatches the statistic calculation by variant.

Constant construction. This row covers only the base constructor.

**Compared paths** · similarities/AfterEffect.java:30–39 and similarities.rs:1017–1035

**Commits** · `e732cd178`

- AfterEffect.java L33 (`java/core/src/java/org/apache/lucene/search/similarities/AfterEffect.java#L33`) · M22079

