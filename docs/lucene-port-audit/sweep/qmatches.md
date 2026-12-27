# Interval matches and match helpers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qmatches-qmatch-wrap"></a>
## Qmatch wrap

Wrap one shared match cursor as a single-document interval iterator. Width delegates, next returns its start or sets the exhausted interval state, and match cost is one.

A document must be selected first. Cloning the shared handle does not duplicate positions.

**Compared paths** · IntervalMatches.java:99–146 and intervals/matches.rs:330–351

**Commits** · `e6a886daa`, `2507b57b2`

- matches.rs L330 (`crates/lucene-search/src/intervals/matches.rs#L330`) · M77399, M77400, M77401, M77402

<a id="qmatches-qmatch-unwrapping"></a>
## Qmatch unwrapping

Both advance to the requested id and precheck the first interval. First next consumes the cached success. Position, gaps and width come from the interval, offsets, submatches and query from the source.

Setup can consume candidate intervals to establish presence. Each further step follows the wrapped iterator.

**Compared paths** · IntervalMatches.java:26–90 and intervals/matches.rs:362–409

**Commits** · `e6a886daa`

- matches.rs L362 (`crates/lucene-search/src/intervals/matches.rs#L362`) · M77403, M77404, M77405, M77406, M77407, M77408, M77409, M77410, M77411, M77412

<a id="qmatches-qmatch-cache"></a>
## Qmatch cache

Minimization callback refreshes all child caches. An elementary match saves four coordinates and a query. For nested matches the full child stream is copied before further movement.

Work per callback scales with cached submatches. Java retains query references, Rust clones nested clauses into new Arcs.

**Compared paths** · CachingMatchesIterator.java:36–59, MinimizingConjunctionIntervalsSource.java:95–100 and intervals/matches.rs:426–457,538–545

**Commits** · `e6a886daa`

- matches.rs L426 (`crates/lucene-search/src/intervals/matches.rs#L426`) · M77413, M77430

<a id="qmatches-qmatch-cache-views"></a>
## Qmatch cache views

Current positions, gaps and width follow the live iterator. Offsets come from first and last snapshots and query from the first snapshot. Rust gives each submatch traversal a cloned cache.

O(cached records) extra handles per traversal. Java reads the backing arrays directly.

**Compared paths** · CachingMatchesIterator.java:63–137, FilterMatchesIterator.java:42–50 and intervals/matches.rs:461–493

**Commits** · `e6a886daa`

- matches.rs L461 (`crates/lucene-search/src/intervals/matches.rs#L461`) · M77414, M77415, M77416, M77417, M77418, M77419, M77420, M77421, M77422

<a id="qmatches-qmatch-cache-replay"></a>
## Qmatch cache replay

A one-based count after advancement indexes four cached coordinates and the associated query. The cursor visits each saved record once.

Rust defaults missing coordinates to −1. Query access expects a nonempty valid record.

**Compared paths** · CachingMatchesIterator.java:78–122 and intervals/matches.rs:503–534

**Commits** · `e6a886daa`

- matches.rs L503 (`crates/lucene-search/src/intervals/matches.rs#L503`) · M77423, M77424, M77425, M77426, M77427, M77428, M77429

<a id="qmatches-qmatch-conjunction"></a>
## Qmatch conjunction

First advance uses cached success, then the interval drives positions and widths. Offset getters scan every child for extrema and propagate missing offsets. Nested results merge child streams or singleton current matches.

O(children) offset work and potential heap merge. Direct combined query access is unsupported internally.

**Compared paths** · ConjunctionMatchesIterator.java:41–127 and intervals/matches.rs:557–611

**Commits** · `e6a886daa`

- matches.rs L557 (`crates/lucene-search/src/intervals/matches.rs#L557`) · M77431, M77432, M77433, M77434, M77435, M77436, M77437, M77438, M77439

<a id="qmatches-qmatch-or"></a>
## Qmatch or

Positions and interval measures delegate to the OR iterator. The current ordinal selects the child for offsets, submatches and originating query.

Rust handles absent ordinals with −1, no child or enclosing query. Timing of ordinal lookup belongs to the underlying iterator.

**Compared paths** · DisjunctionIntervalsSource.java:373–425 and intervals/matches.rs:626–664

**Commits** · `e6a886daa`, `1561bf12a`

- matches.rs L626 (`crates/lucene-search/src/intervals/matches.rs#L626`) · M77440, M77441, M77442, M77443, M77444, M77445, M77446, M77447, M77448, M77449

<a id="qmatches-qmatch-repeat"></a>
## Qmatch repeat

Both advance copy i to occurrence i, reject incomplete windows, emit the first window then advance last copy before others. Extremes come from outer copies. Merge nested or singleton matches on demand.

For R copies successful initialization performs R(R+1)/2 next calls and each additional window takes R. Query getter unsupported internally.

**Compared paths** · RepeatingIntervalsSource.java:231–303 and intervals/matches.rs:677–731

**Commits** · `e6a886daa`

- matches.rs L677 (`crates/lucene-search/src/intervals/matches.rs#L677`) · M77450, M77451, M77452, M77453, M77454, M77455, M77456, M77457

<a id="qmatches-qmatch-repeat-size"></a>
## Qmatch repeat size

Sum inclusive child lengths for width and subtract them from enclosing span for gaps. Rust uses explicit wrapping i32 arithmetic.

Linear in repeat count per measure. This comparison concerns the matches iterator, not the separate scorer ring.

**Compared paths** · RepeatingIntervalsSource.java:306–321 and intervals/matches.rs:732–758

**Commits** · `e6a886daa`

- matches.rs L732 (`crates/lucene-search/src/intervals/matches.rs#L732`) · M77458, M77459

<a id="qmatches-qmatch-minimum"></a>
## Qmatch minimum

Cached first step and interval coordinates follow the minimum matcher. Active iterators identify caches for minimum start, maximum end and merged details. Rust uses indices in place of Java identity-map keys.

Offset scans scale with active sources. End starts at zero in both. Rust substitutes the enclosing query for Java null.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:260–270,332–407 and intervals/matches.rs:771–822

**Commits** · `e6a886daa`

- matches.rs L771 (`crates/lucene-search/src/intervals/matches.rs#L771`) · M77460, M77461, M77462, M77463, M77464, M77465, M77466, M77467, M77468

<a id="qmatches-qmatch-occurrences"></a>
## Qmatch occurrences

Rust recursively gathers one doc's occurrences by field and term or debug-rendered pattern, including fixed-field overrides. Multi-term expansion streams candidates, counts doc hits with Java postincrement semantics and stores matching occurrences.

Memory follows all retained positions and payloads. Memo lookup precedes capability checks. Java opens iterators as child sources are requested.

**Compared paths** · TermIntervalsSource.java:145–193, PayloadFilteredTermIntervalsSource.java:151–211, MultiTermIntervalsSource.java:85–109 and intervals/matches.rs:846–962

**Commits** · `e6a886daa`, `15bddfec0`

- matches.rs L846 (`crates/lucene-search/src/intervals/matches.rs#L846`) · M77469, M77470

<a id="qmatches-qmatch-build"></a>
## Qmatch build

Builds occurrence cursors and merges expansions. Fixed fields redirect lookup. OR omits absent children, repeats build independent copies, filters, extensions and offsets wrap a single cursor, and differences retain the minuend. Block and containment require all children, ordered and unordered cache minimizing matches, and minimum clauses count survivors.

Uses shared mutable handles and cached callbacks. Contained-by and overlapping report only the first source. Some binary combinations clone subtrees. Work includes the already completed gather.

**Compared paths** · ConjunctionIntervalsSource.java:71–89, MinimizingConjunctionIntervalsSource.java:55–75, DisjunctionIntervalsSource.java:85–104, MinimumShouldMatchIntervalsSource.java:66–90, RepeatingIntervalsSource.java:75–85, FilteredIntervalsSource.java:111–124 and intervals/matches.rs:978–1210

**Commits** · `e6a886daa`, `2507b57b2`, `8b9f839a0`

- matches.rs L978 (`crates/lucene-search/src/intervals/matches.rs#L978`) · M77471

<a id="qmatches-qmatch-no-offset"></a>
## Qmatch no offset

Both hide start and end offsets with −1 on extension. Positions, progression, details, gaps, width and originating query delegate.

Constant forwarding overhead. No byte offset is inferred from a positional extension.

**Compared paths** · ExtendedIntervalsSource.java:52–117 and intervals/matches.rs:1218–1248

**Commits** · `e6a886daa`

- matches.rs L1218 (`crates/lucene-search/src/intervals/matches.rs#L1218`) · M77472, M77473, M77474, M77475, M77476, M77477, M77478, M77479, M77480

<a id="qmatches-qmatch-all"></a>
## Qmatch all

Collect each child or abort on first absence. Advance the combined iterator to the target and prefetch one real interval before exposing its cached first step.

O(children) handles before interval work. Rust has already gathered occurrences.

**Compared paths** · ConjunctionIntervalsSource.java:65–89 and intervals/matches.rs:1253–1284

**Commits** · `e6a886daa`

- matches.rs L1253 (`crates/lucene-search/src/intervals/matches.rs#L1253`) · M77481, M77482

<a id="qmatches-qmatch-difference"></a>
## Qmatch difference

Missing minuend yields no iterator. Missing subtrahend passes through the minuend. Otherwise a wrapped relative iterator controls positions while the minuend supplies details.

Second child construction is conditional. Gathering preceded these decisions.

**Compared paths** · DifferenceIntervalsSource.java:52–64 and intervals/matches.rs:1287–1306

**Commits** · `e6a886daa`, `2507b57b2`

- matches.rs L1287 (`crates/lucene-search/src/intervals/matches.rs#L1287`) · M77483

<a id="qmatches-qmatch-root"></a>
## Qmatch root

The field factory returns a match stream labelled with the enclosing interval query. Rust owns gathered occurrences and a cloned source for subsequent iterator construction. Java opens matches from the leaf supplier.

First probe checks for a non-null iterator. Rust recreates the iterator at field access while Java reuses the first one.

**Compared paths** · IntervalQuery.java:171–186, MatchesUtils.java:106–141 and intervals/matches.rs:1310–1337

**Commits** · `e6a886daa`

- matches.rs L1310 (`crates/lucene-search/src/intervals/matches.rs#L1310`) · M77484

<a id="qmatches-qmatch-payload"></a>
## Qmatch payload

A shared closure accepts optional borrowed payload bytes, preserving the null case and predicate call per candidate. Debug prints a fixed filter label.

The call cost is user-defined. The closure is shared across source clones.

**Compared paths** · Intervals.java:82–91, PayloadFilteredTermIntervalsSource.java:117–125,202–211 and intervals/mod.rs:70–82

**Commits** · `e6a886daa`

- mod.rs L70 (`crates/lucene-search/src/intervals/mod.rs#L70`) · M77485, M77486, M77487

<a id="qmatches-qmatch-pattern"></a>
## Qmatch pattern

Compare matching variants by raw pattern bytes, text, endpoints plus flags, or automaton and binary mode. At field binding the pattern becomes a concrete multi-term source, cloning data or sharing automata.

Java compares compiled automata within the enclosing source. Structural equality does not establish language equivalence across variant kinds.

**Compared paths** · Intervals.java:175–178,205–210,239–243,281–297,337–342,370–371, MultiTermIntervalsSource.java:173–179 and intervals/mod.rs:111–178

**Commits** · `e6a886daa`

- mod.rs L111 (`crates/lucene-search/src/intervals/mod.rs#L111`) · M77488, M77489

<a id="qmatches-qmatch-filter-hooks"></a>
## Qmatch filter hooks

Filter equality compares kind and limit or script name. Rust adds a per-iterator scripted evaluator with a fallible start, end and gaps predicate, corresponding to Java's generic accept hook.

The script implementation is external to these declarations. Equal names do not compare code.

**Compared paths** · FilteredIntervalsSource.java:38–73,86–105,143–147 and intervals/mod.rs:198–219

**Commits** · `8b9f839a0`

- mod.rs L198 (`crates/lucene-search/src/intervals/mod.rs#L198`) · M77490, M77491, M77492

<a id="qmatches-qmatch-source-eq"></a>
## Qmatch source eq

Both compare structural children, ordered except for disjunctions. Payload predicates, repeat display names and pull-up flags are omitted. Multi-term equality includes expansion limit, name and pattern. Rust uses bidirectional membership scans for OR equality.

The OR helper assumes deduplicated input. Membership scans can visit both child arrays quadratically, with recursive equality below them.

**Compared paths** · DisjunctionIntervalsSource.java:107–117, RepeatingIntervalsSource.java:109–113, MinimumShouldMatchIntervalsSource.java:131–135, MultiTermIntervalsSource.java:173–179 and intervals/mod.rs:320–462

**Commits** · `e6a886daa`

- mod.rs L320 (`crates/lucene-search/src/intervals/mod.rs#L320`) · M77493, M77494

<a id="qmatches-qmatch-source-text"></a>
## Qmatch source text

Render each variant recursively, repeating named runs and preserving argument order except for OR, which sorts child strings using UTF-16 code units like Java.

Temporary strings scale with rendered child text. Comparison work grows with common prefixes. Raw byte terms use lossy UTF-8 in Rust.

**Compared paths** · DisjunctionIntervalsSource.java:120–125, RepeatingIntervalsSource.java:116–125, MinimumShouldMatchIntervalsSource.java:122–127, FilteredIntervalsSource.java:156–157 and intervals/mod.rs:466–551

**Commits** · `e6a886daa`, `8b9f839a0`

- mod.rs L466 (`crates/lucene-search/src/intervals/mod.rs#L466`) · M77495, M77496, M77497

<a id="qmatches-qmatch-extents"></a>
## Qmatch extents

Leaf and offset extents are one, no-match zero, conjunctions sum, OR minimizes, repeat delegates and relative nodes select the returned child. Extensions cap negative wrapped totals. Threshold nodes sort extents and add the smallest required set.

Explicit i32 wrapping tracks Java sums. Threshold setup uses O(N) workspace and O(N log N) sorting.

**Compared paths** · BlockIntervalsSource.java:60–65, MinimumShouldMatchIntervalsSource.java:103–113, RepeatingIntervalsSource.java:94–96, ExtendedIntervalsSource.java:126–131 and intervals/mod.rs:564–612

**Commits** · `e6a886daa`

- mod.rs L564 (`crates/lucene-search/src/intervals/mod.rs#L564`) · M77499

<a id="qmatches-qmatch-pull-up"></a>
## Qmatch pull up

Pull up enabled OR children, distribute order-sensitive compositions and width wrappers, and map fixed-field, extension and relative operators over selected children. Unexpanded sources remain singleton alternatives.

Rust clones owned subtrees, including unchanged operands. Disabled pull-up keeps the OR intact. Empty extensions and one-child fixed sources retain their wrapper.

**Compared paths** · DisjunctionIntervalsSource.java:146–151, ExtendedIntervalsSource.java:135–142, FixedFieldIntervalsSource.java:60–67, ContainedByIntervalsSource.java:83–84, OverlappingIntervalsSource.java:79–82 and intervals/mod.rs:615–701

**Commits** · `e6a886daa`

- mod.rs L615 (`crates/lucene-search/src/intervals/mod.rs#L615`) · M77500

<a id="qmatches-qmatch-split"></a>
## Qmatch split

Group all extent-one alternatives into a single OR before appending remaining alternatives. Unary pull-up maps each resulting source once.

Classification includes recursively computing minimum extent and simplifying the singleton group. Unary path lacks the list product guard.

**Compared paths** · Disjunctions.java:66–94 and intervals/mod.rs:706–722,758–766

**Commits** · `e6a886daa`

- mod.rs L706 (`crates/lucene-search/src/intervals/mod.rs#L706`) · M77501, M77503

<a id="qmatches-qmatch-products"></a>
## Qmatch products

Start with one empty list, append a single disjunct to every row or form the Cartesian product after checking the clause limit. Rust uses saturating multiplication and clones each prior source list.

Java copies lists of references. Rust term growth depends on payload and subtree sizes as well as row count.

**Compared paths** · Disjunctions.java:33–62 and intervals/mod.rs:726–755

**Commits** · `e6a886daa`

- mod.rs L726 (`crates/lucene-search/src/intervals/mod.rs#L726`) · M77502

<a id="qmatches-qmatch-term"></a>
## Qmatch term

Factories own term bytes and optionally retain the supplied predicate. The field is bound later at iterator creation.

Cost depends on whether byte conversion allocates. Factory performs no postings checks.

**Compared paths** · Intervals.java:69–91 and intervals/mod.rs:773–787

**Commits** · `e6a886daa`

- mod.rs L773 (`crates/lucene-search/src/intervals/mod.rs#L773`) · M77504, M77505

<a id="qmatches-qmatch-phrase"></a>
## Qmatch phrase

Single terms and sources unwrap. Multi-source phrases distribute disjunctions, flatten nested blocks by one already-normalized level, and combine alternatives via OR.

Flattening moves owned children. Cost includes upstream Cartesian expansion, plus downstream deduplication.

**Compared paths** · Intervals.java:97–115, BlockIntervalsSource.java:30–52 and intervals/mod.rs:790–807,1206–1215

**Commits** · `e6a886daa`

- mod.rs L790 (`crates/lucene-search/src/intervals/mod.rs#L790`) · M77506, M77507, M77536

<a id="qmatches-qmatch-simplify"></a>
## Qmatch simplify

Default OR enables pull-up. Simplification flattens eligible nested disjunctions, removes duplicates and returns a sole survivor directly. Rust maintains a first-seen vector with membership checks while Java uses a set.

Distinct-source insertion cost depends on current vector length and structural equality. No product is computed for a flat OR.

**Compared paths** · Intervals.java:123–151, DisjunctionIntervalsSource.java:42–67 and intervals/mod.rs:555–559,811–832,1238–1250

**Commits** · `e6a886daa`

- mod.rs L555 (`crates/lucene-search/src/intervals/mod.rs#L555`) · M77498, M77508, M77509, M77539

<a id="qmatches-qmatch-pattern-factories"></a>
## Qmatch pattern factories

The common factory rejects expansion limits above the clause count and retains a pattern and display name. Prefix appends a star, wildcard retains the text and regexp checks syntax. Java constructs compiled automata immediately.

Rust stores prefix and wildcard bytes and regex text. Later term visitation controls actual expansion cost.

**Compared paths** · Intervals.java:175–178,205–210,239–243, MultiTermIntervalsSource.java:43–55 and intervals/mod.rs:834–875

**Commits** · `e6a886daa`

- mod.rs L834 (`crates/lucene-search/src/intervals/mod.rs#L834`) · M77510, M77511, M77512, M77513

<a id="qmatches-qmatch-range-factory"></a>
## Qmatch range factory

Range retains optional byte endpoints and both inclusion flags. The diagnostic text uses a star for absent ends and the Java trailing space after an absent lower endpoint.

Name does not encode inclusivity. Raw bound comparison is delegated to the bound term source.

**Compared paths** · Intervals.java:281–297 and intervals/mod.rs:878–906

**Commits** · `e6a886daa`

- mod.rs L878 (`crates/lucene-search/src/intervals/mod.rs#L878`) · M77514

<a id="qmatches-qmatch-automata"></a>
## Qmatch automata

Fuzzy construction validates edits and prefix, clamps the prefix in code points and builds a Levenshtein suffix automaton with the requested transposition mode. Explicit automata retain their binary mode and pattern text.

Prefix and suffix buffers scale with term length. Fuzzy automaton construction precedes checking the expansion count.

**Compared paths** · Intervals.java:337–342,370–371, FuzzyQuery.java:168–193 and intervals/mod.rs:910–967

**Commits** · `e6a886daa`

- mod.rs L910 (`crates/lucene-search/src/intervals/mod.rs#L910`) · M77515, M77516

<a id="qmatches-qmatch-width-and-gaps"></a>
## Qmatch width and gaps

Width wraps a single source. Maximum gaps distributes the filter across pulled-up alternatives before OR. Extension stores the before and after distances for position adjustment.

Extra work for gap-sensitive branching depends on pulled-up alternatives. Width pull-up can still happen in a parent.

**Compared paths** · Intervals.java:380–413, FilteredIntervalsSource.java:31–73 and intervals/mod.rs:970–998

**Commits** · `e6a886daa`

- mod.rs L970 (`crates/lucene-search/src/intervals/mod.rs#L970`) · M77517, M77518, M77519

<a id="qmatches-qmatch-runs"></a>
## Qmatch runs

Collapse adjacent equal sources to counts in encounter order. A count of one preserves the source and a sole repeated run acquires the ORDERED label. Rust clones each representative.

Linear run scan with structural comparisons. Rust guards the final run on empty input while Java indexes the first run member.

**Compared paths** · OrderedIntervalsSource.java:29–56, RepeatingIntervalsSource.java:44–63 and intervals/mod.rs:1001–1031,1218–1234

**Commits** · `e6a886daa`

- mod.rs L1001 (`crates/lucene-search/src/intervals/mod.rs#L1001`) · M77520, M77537, M77538

<a id="qmatches-qmatch-unordered"></a>
## Qmatch unordered

Count equal sources across all positions and retain first occurrence order. Convert counts to repeats and unwrap a single result. Nonoverlap combines the two ordered permutations with OR.

Java counts in LinkedHashMap. Rust searches prior representatives and clones both inputs for the second ordering.

**Compared paths** · Intervals.java:437–447, UnorderedIntervalsSource.java:34–56 and intervals/mod.rs:1034–1070

**Commits** · `e6a886daa`

- mod.rs L1034 (`crates/lucene-search/src/intervals/mod.rs#L1034`) · M77521, M77522

<a id="qmatches-qmatch-relations"></a>
## Qmatch relations

Bind a field override or preserve source and reference ordering for overlap and difference. Within uses containment after symmetric extension, while not-within excludes overlap with the extended reference.

Direct wrappers add constant nodes. Containment may distribute alternatives.

**Compared paths** · Intervals.java:456–511, FixedFieldIntervalsSource.java:39–51 and intervals/mod.rs:1073–1115

**Commits** · `e6a886daa`

- mod.rs L1073 (`crates/lucene-search/src/intervals/mod.rs#L1073`) · M77523, M77524, M77525, M77526, M77527

<a id="qmatches-qmatch-containment"></a>
## Qmatch containment

All four factories pull up the containing operand, reconstruct each alternative with the other fixed operand and simplify by OR. Negative variants preserve minuend and subtrahend order.

Rust clones the fixed operand for each alternative. Cost grows with subtree size and number of branches.

**Compared paths** · NotContainingIntervalsSource.java:27–29, ContainingIntervalsSource.java:31–32, NotContainedByIntervalsSource.java:27–29, ContainedByIntervalsSource.java:28–29 and intervals/mod.rs:1118–1157

**Commits** · `e6a886daa`

- mod.rs L1118 (`crates/lucene-search/src/intervals/mod.rs#L1118`) · M77528, M77529, M77530, M77531

<a id="qmatches-qmatch-min-factory"></a>
## Qmatch min factory

A threshold equal to arity becomes unordered. A larger threshold becomes no-match with a rendered reason. Otherwise retain the source list and threshold.

Neither factory performs a positive lower bound check here. Invalid high threshold triggers rendering of all child descriptions.

**Compared paths** · Intervals.java:567–578,599–600 and intervals/mod.rs:1160–1179,1200–1202

**Commits** · `e6a886daa`

- mod.rs L1160 (`crates/lucene-search/src/intervals/mod.rs#L1160`) · M77532, M77535

<a id="qmatches-qmatch-boundaries"></a>
## Qmatch boundaries

Before and after choose the position immediately preceding or following the reference, extend it to the corresponding integer limit and select contained sources.

The sentinel and boundary arithmetic reside in the offset and extension iterators.

**Compared paths** · Intervals.java:582–591 and intervals/mod.rs:1182–1197

**Commits** · `e6a886daa`

- mod.rs L1182 (`crates/lucene-search/src/intervals/mod.rs#L1182`) · M77533, M77534

<a id="qmatches-qmatch-score"></a>
## Qmatch score

Require finite positive pivot and exponent. Saturation uses the float complement ratio. Sigmoid caches pivot power, computes the frequency power in double, then narrows the weighted result. Explanations reuse score and expose three or four inputs.

Constant state and one power per sigmoid score. Static formula comparison does not establish bit-identical transcendental results.

**Compared paths** · IntervalScoreFunction.java:26–40,65–87,114–146 and intervals/mod.rs:1263–1352

**Commits** · `e6a886daa`

- mod.rs L1263 (`crates/lucene-search/src/intervals/mod.rs#L1263`) · M77540, M77541, M77542, M77543

<a id="qmatches-qmatch-query"></a>
## Qmatch query

Construct field and source with default pivot one or validated custom scoring. Equality omits the score function in both. Rendering omits the requested field when equal. Rust boxes this as an extended clause.

Construction moves owned data. Description and comparison costs follow source complexity.

**Compared paths** · IntervalQuery.java:71–118,135–145 and intervals/mod.rs:1367–1429

**Commits** · `e6a886daa`

- mod.rs L1367 (`crates/lucene-search/src/intervals/mod.rs#L1367`) · M77544, M77545, M77546, M77547, M77548, M77549, M77550

<a id="qmatches-qmatch-test-factories"></a>
## Qmatch test factories

The term fixture drives singleton simplification, adjacent and unordered repeats, nested block and OR flattening, disabled rewriting, set equality and alternative orderings.

Small construction assertions read only. They do not time branch growth.

**Compared paths** · Intervals.java:69–151,423–447, BlockIntervalsSource.java:30–51 and intervals/tests.rs:3–65

**Commits** · `e6a886daa`

- tests.rs L3 (`crates/lucene-search/src/intervals/tests.rs#L3`) · M77551, M77552

<a id="qmatches-qmatch-test-display"></a>
## Qmatch test display

The table pairs constructed sources with their expected descriptions and minimum extents. Special cases cover extreme integer arithmetic, an empty OR and score pivots.

Checks rendered source properties, separate from iterator execution.

**Compared paths** · Intervals.java:175–371,456–600, IntervalQuery.java:71–118 and intervals/tests.rs:69–211

**Commits** · `e6a886daa`, `3f59e1f06`

- tests.rs L69 (`crates/lucene-search/src/intervals/tests.rs#L69`) · M77553

<a id="qmatches-qmatch-test-identity"></a>
## Qmatch test identity

Exercises which inputs affect equality, including predicate omission on payload terms, repeated-source labels, score functions, fields and pattern choices.

Examples address selected structural pairs, not hash distribution or transitivity over all inputs.

**Compared paths** · IntervalQuery.java:135–145, RepeatingIntervalsSource.java:109–125, MultiTermIntervalsSource.java:173–180, PayloadFilteredTermIntervalsSource.java:249–272 and intervals/tests.rs:216–300

**Commits** · `e6a886daa`

- tests.rs L216 (`crates/lucene-search/src/intervals/tests.rs#L216`) · M77554

<a id="qmatches-qmatch-test-pullup"></a>
## Qmatch test pullup

Checks alternative propagation across ordering, width, extension, fixed fields, overlap and containment. Also compared explicit automata, empty disjunction and disabled rewriting cases.

Small source trees exercise factory transformations only.

**Compared paths** · Disjunctions.java:33–94, FixedFieldIntervalsSource.java:60–67, ExtendedIntervalsSource.java:135–142 and intervals/tests.rs:304–349,399–419

**Commits** · `e6a886daa`, `4d828c1f2`

- tests.rs L304 (`crates/lucene-search/src/intervals/tests.rs#L304`) · M77555, M77558

<a id="qmatches-qmatch-test-limits"></a>
## Qmatch test limits

Two forty-branch blocks produce a product above 1024. The test expects refusal and also checks regexp syntax, edit and prefix argument validation.

Construction errors are separate from expansion while reading a term dictionary.

**Compared paths** · Disjunctions.java:43–45, Intervals.java:239–243,337–342, MultiTermIntervalsSource.java:43–55 and intervals/tests.rs:353–369

**Commits** · `e6a886daa`

- tests.rs L353 (`crates/lucene-search/src/intervals/tests.rs#L353`) · M77556

<a id="qmatches-qmatch-test-score"></a>
## Qmatch test score

Asserts invalid pivot and exponent rejection, saturation and sigmoid values, and the child layout in explanations.

Small finite examples do not check every floating-point edge.

**Compared paths** · IntervalScoreFunction.java:26–40,65–87,114–146 and intervals/tests.rs:373–393

**Commits** · `e6a886daa`

- tests.rs L373 (`crates/lucene-search/src/intervals/tests.rs#L373`) · M77557

<a id="qmatches-qmatch-test-expansion"></a>
## Qmatch test expansion

Builds one positional document containing 300 distinct p0 terms and checks acceptance at cap 300 and rejection at 299.

The fixture targets scorer expansion. It does not exercise the matches iterator. No test execution.

**Compared paths** · MultiTermIntervalsSource.java:58–81 and intervals/tests.rs:422–502

**Commits** · `15bddfec0`

- tests.rs L422 (`crates/lucene-search/src/intervals/tests.rs#L422`) · M77559, M77560

<a id="qmatches-qmatch-test-merge"></a>
## Qmatch test merge

Builds term and list iterators and drains them to compare ordering, duplicate intervals, missing positions and offset fallback, empty and single inputs and filter delegation.

Synthetic sequences cover cursor behavior independently of codec reads.

**Compared paths** · DisjunctionMatchesIterator.java:182–261, FilterMatchesIterator.java:33–70 and matches/tests.rs:4–82

**Commits** · `cf85e49ba`, `4f0de322b`

- tests.rs L4 (`crates/lucene-search/src/matches/tests.rs#L4`) · M78140, M78141, M78142, M78143, M78144

<a id="qmatches-qmatch-test-fields"></a>
## Qmatch test fields

A field supplier clones its input for repeat visits. Assertions cover no-term markers, merging by field and breadth-first discovery of outer and inner names.

The field sets are small and the supplier has no external side effects.

**Compared paths** · NamedMatches.java:43–85, MatchesUtils.java:44–142 and matches/tests.rs:84–149

**Commits** · `cf85e49ba`, `4f0de322b`

- tests.rs L84 (`crates/lucene-search/src/matches/tests.rs#L84`) · M78145, M78146, M78147

<a id="qmatches-qmatch-test-phrase"></a>
## Qmatch test phrase

Position records carry explicit offsets. Expected exact spans follow the leading term, with reversed term order and zero inputs checked separately.

Synthetic exact positions only. No tests were run.

**Compared paths** · PhraseWeight.java:106–159, ExactPhraseMatcher.java:95–170 and matches/tests.rs:151–172

**Commits** · `cf85e49ba`, `4f0de322b`

- tests.rs L151 (`crates/lucene-search/src/matches/tests.rs#L151`) · M78148, M78149

<a id="qmatches-qmatch-contract"></a>
## Qmatch contract

Match iterators expose next, current positions and offsets, query and optional submatches. Matches provides repeatable field access, fields, child matches and optional name and sentinel identity.

Rust returns owned field lists and defaults to no child iterator, no name and an ordinary match. Cost depends on implementation.

**Compared paths** · Matches.java:33–45, MatchesIterator.java:38–94 and matches.rs:59–96

**Commits** · `4f0de322b`

- matches.rs L59 (`crates/lucene-search/src/matches.rs#L59`) · M78150, M78151, M78152, M78153, M78154, M78155, M78156, M78157, M78158, M78159, M78160, M78161

<a id="qmatches-qmatch-marker"></a>
## Qmatch marker

A successful match with no contributing terms produces no iterator for any field, empty field and child lists and positive marker identification.

Constant state. Distinct from an absent match.

**Compared paths** · MatchesUtils.java:44–60 and matches.rs:111–122

**Commits** · `4f0de322b`

- matches.rs L111 (`crates/lucene-search/src/matches.rs#L111`) · M78162, M78163, M78164, M78165

<a id="qmatches-qmatch-supplier"></a>
## Qmatch supplier

Probe the supplier at construction to distinguish an absent match. Wrong fields receive no iterator. The sole field has no child matches. Java saves the initial iterator while Rust invokes the factory on each matching field request.

Construction and retrieval costs depend on the supplier. Fresh iterators require repeatable inputs.

**Compared paths** · MatchesUtils.java:106–141 and matches.rs:135–159

**Commits** · `4f0de322b`

- matches.rs L135 (`crates/lucene-search/src/matches.rs#L135`) · M78166, M78167, M78168, M78169

<a id="qmatches-qmatch-amalgamation"></a>
## Qmatch amalgamation

Count children with terms. Return absent, marker, sole contributing child or a merger retaining all children. Merge requested field iterators and expose distinct fields in encounter order. Java uses stream distinct, Rust searches the output vector.

Field enumeration work depends on child count and how many distinct fields have accumulated.

**Compared paths** · MatchesUtils.java:63–102 and matches.rs:167–219

**Commits** · `4f0de322b`

- matches.rs L167 (`crates/lucene-search/src/matches.rs#L167`) · M78170, M78171, M78172, M78173, M78174

<a id="qmatches-qmatch-merge-factory"></a>
## Qmatch merge factory

An empty iterator vector becomes absent, a single child passes through, and multiple inputs create the priority queue merger.

The first two cases avoid advancing children. An empty vector differs from several exhausted inputs.

**Compared paths** · MatchesUtils.java:145–147, DisjunctionMatchesIterator.java:182–186 and matches.rs:224–230

**Commits** · `4f0de322b`

- matches.rs L224 (`crates/lucene-search/src/matches.rs#L224`) · M78175

<a id="qmatches-qmatch-names"></a>
## Qmatch names

Wrap the inner matches, delegate field and child access, expose the wrapper name and traverse children breadth first with a deque to recover named nodes.

Traversal cost grows with visited nodes and the live frontier plus output names.

**Compared paths** · NamedMatches.java:43–85 and matches.rs:243–284

**Commits** · `4f0de322b`

- matches.rs L243 (`crates/lucene-search/src/matches.rs#L243`) · M78176, M78177, M78178, M78179, M78180, M78181, M78182

<a id="qmatches-qmatch-list"></a>
## Qmatch list

Term occurrences map to four i32 values each, duplicating position for both ends. A cursor advances by one record and getters share a checked lookup with a minus-one fallback. The query is shared by Arc.

Rust uses 16 bytes of tuple payload per occurrence and constant-time subsequent steps. Java term iteration reads postings on demand.

**Compared paths** · TermMatchesIterator.java:32–75, PhraseWeight.java:106–159 and matches.rs:302–345

**Commits** · `4f0de322b`, `5ff617e89`

- matches.rs L302 (`crates/lucene-search/src/matches.rs#L302`) · M78183, M78184, M78185, M78186, M78187, M78188, M78189, M78190

<a id="qmatches-qmatch-filter"></a>
## Qmatch filter

Pass through advancement, four endpoint getters, nested matches and query to one inner iterator without buffering or changing order.

Constant wrapper state plus the inner implementation.

**Compared paths** · FilterMatchesIterator.java:33–70 and matches.rs:355–375

**Commits** · `4f0de322b`

- matches.rs L355 (`crates/lucene-search/src/matches.rs#L355`) · M78191, M78192, M78193, M78194, M78195, M78196, M78197

<a id="qmatches-qmatch-heap-setup"></a>
## Qmatch heap setup

Compare start then end with inclusive tie on the end. Offsets substitute only when both starts are unavailable. Advance each input once and add successes to a one-based heap.

Space proportional to supplied children and at most logarithmic insertion work per active child. Root access presumes a nonempty heap.

**Compared paths** · DisjunctionMatchesIterator.java:192–216 and matches.rs:389–426

**Commits** · `4f0de322b`

- matches.rs L389 (`crates/lucene-search/src/matches.rs#L389`) · M78198, M78199, M78200, M78201, M78202

<a id="qmatches-qmatch-heap-repair"></a>
## Qmatch heap repair

Insert by moving up toward the parent, select the lesser child during downward repair and replace the removed root with the last occupied entry. Equal children follow the same right-child tie choice.

Each repair visits at most heap height levels, using the endpoint comparison above.

**Compared paths** · util/PriorityQueue.java:226–237,304–334 and matches.rs:429–475

**Commits** · `4f0de322b`

- matches.rs L429 (`crates/lucene-search/src/matches.rs#L429`) · M78203, M78204, M78205

<a id="qmatches-qmatch-heap-step"></a>
## Qmatch heap step

The first step reports the preadvanced root. Later steps advance the root, pop exhausted inputs and repair when children remain. Current endpoints, query and nested matches delegate to the winning child.

Logarithmic heap work plus one child advance. Repeated exhaustion returns false in Rust. Getters require a live root except the guarded child lookup.

**Compared paths** · DisjunctionMatchesIterator.java:219–262 and matches.rs:479–520

**Commits** · `4f0de322b`

- matches.rs L479 (`crates/lucene-search/src/matches.rs#L479`) · M78206, M78207, M78208, M78209, M78210, M78211, M78212

<a id="qmatches-qmatch-leaf-interface"></a>
## Qmatch leaf interface

Common codec and memory leaf contracts separate index options and position support, per-document occurrences, ordered expanded terms and fuzzy terms selected over the leaf. Returned occurrences and expansions use owned vectors.

Interface establishes data shape and ordering. Implementations control term and postings access and are outside this group.

**Compared paths** · TermQuery.java:98–111, AbstractMultiTermQueryConstantScoreWrapper.java:203–212, FuzzyQuery.java:204–209 and matches.rs:538–552

**Commits** · `17879c70d`

- matches.rs L538 (`crates/lucene-search/src/matches.rs#L538`) · M78213, M78214, M78215, M78216, M78217

