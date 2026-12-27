# Span containment and expansion

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries24-unordered-tail"></a>
## Unordered tail

Use wrapping end minus earliest start and collect in child order.

See EX302 and EX303 for limits on equivalence.

**Compared paths** · NearSpansUnordered.java:160–170 and spans/mod.rs:875–884

**Commits** · `4f1a01cc0`

- NearSpansUnordered.java L160 (`java/queries/src/java/org/apache/lucene/queries/spans/NearSpansUnordered.java#L160`) · M33791, M33792

<a id="pqueries24-collector-interface"></a>
## Collector interface

Pass current leaf posting, term and position to collection with explicit reset.

Payload handling belongs to concrete collectors.

**Compared paths** · SpanCollector.java:38–41 and spans/mod.rs:47–56

**Commits** · `4f1a01cc0`

- SpanCollector.java L38 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanCollector.java#L38`) · M33793, M33794

<a id="pqueries24-contain-inputs"></a>
## Contain inputs

Store ordered operands and project big field. Require equal field identities.

EX482 covers the absent pair.

**Compared paths** · SpanContainQuery.java:36–57 SpanContainingQuery.java:37–39 and spans/mod.rs:2065–2082,2117–2134,2311–2319

**Commits** · `4f1a01cc0`

- SpanContainQuery.java L36 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainQuery.java#L36`) · M33795, M33796, M33797, M33798
- SpanContainingQuery.java L37 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainingQuery.java#L37`) · M33808

<a id="pqueries24-contain-weight"></a>
## Contain weight

Both sides contribute terms. Missing big short circuits before opening little, either absence empties result.

Rust combines this in node dispatch without Java weight objects.

**Compared paths** · SpanContainQuery.java:64–96 SpanContainingQuery.java:46–90 and spans/mod.rs:1680–1693,1847–1862

**Commits** · `4f1a01cc0`

- SpanContainQuery.java L64 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainQuery.java#L64`) · M33799, M33800, M33801
- SpanContainingQuery.java L46 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainingQuery.java#L46`) · M33810, M33811, M33812

<a id="pqueries24-contain-format"></a>
## Contain format

Render operator then big and little recursively.

Rust Display lacks caller default field.

**Compared paths** · SpanContainQuery.java:99–108 SpanContainingQuery.java:41–44 and spans/mod.rs:2408–2409

**Commits** · `4f1a01cc0`

- SpanContainQuery.java L99 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainQuery.java#L99`) · M33802
- SpanContainingQuery.java L41 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainingQuery.java#L41`) · M33809

<a id="pqueries24-contain-rewrite"></a>
## Contain rewrite

Propagate rewrite to both ordered children and preserve operator.

Java can reuse unchanged shell. Rust owns rewritten nodes.

**Compared paths** · SpanContainQuery.java:110–125 and spans/mod.rs:2175–2273

**Commits** · `4f1a01cc0`

- SpanContainQuery.java L110 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainQuery.java#L110`) · M33803

<a id="pqueries24-contain-identity"></a>
## Contain identity

Field gate then MUST traversal in operand order. Enum variant distinguishes direction.

No requirement of matching JVM hash values. Rust constructs owned clauses for visits.

**Compared paths** · SpanContainQuery.java:127–152 and spans/mod.rs:1847–1862,2117–2134 and query_visitor.spans/rs.rs:690–698

**Commits** · `4f1a01cc0`

- SpanContainQuery.java L127 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainQuery.java#L127`) · M33804, M33805, M33806, M33807

<a id="pqueries24-contain-position"></a>
## Contain position

Prime both sides, bring little to big start or later, test inclusive end and reuse current little. Emit big extent and collect both.

Forward cursors avoid Cartesian materialization. Nested two-phase inputs depend on correct priming.

**Compared paths** · SpanContainingQuery.java:93–132 and spans/mod.rs:889–1024

**Commits** · `4f1a01cc0`

- SpanContainingQuery.java L93 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainingQuery.java#L93`) · M33813, M33814

<a id="pqueries24-contain-score"></a>
## Contain score

Combine positional children and select similarity and field norms at execution.

Java ANDs child cacheability. No corresponding independent containment weight hook here.

**Compared paths** · SpanContainingQuery.java:136–150 and spans/mod.rs:1680–1693 and exec/spans.spans/rs.rs:217–240,367–371

**Commits** · `4f1a01cc0`

- SpanContainingQuery.java L136 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanContainingQuery.java#L136`) · M33815, M33816

<a id="pqueries24-span-doc-heap"></a>
## Span doc heap

Zero-based heap of indexes by child doc with parent ceil(i/2) minus one for nonroot.

Linear space for children and indexes.

**Compared paths** · SpanDisiPriorityQueue.java:32–58 and spans/mod.rs:1031–1140

**Commits** · `4f1a01cc0`

- SpanDisiPriorityQueue.java L32 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanDisiPriorityQueue.java#L32`) · M33817, M33818, M33819, M33820, M33821, M33822

<a id="pqueries24-span-doc-ties"></a>
## Span doc ties

Recurse through equal-doc descendants and prepend ties. Reuse list via take and restore.

Work scales with ties and their immediate children.

**Compared paths** · SpanDisiPriorityQueue.java:61–95 and spans/mod.rs:1144–1191

**Commits** · `4f1a01cc0`

- SpanDisiPriorityQueue.java L61 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanDisiPriorityQueue.java#L61`) · M33823, M33824, M33825

<a id="pqueries24-span-doc-sift"></a>
## Span doc sift

Strict smaller comparison on insertion and root repair. Advance root in place.

Fixed children retain exhausted entries. No standalone replacement or removal API needed here.

**Compared paths** · SpanDisiPriorityQueue.java:97–165 and spans/mod.rs:1051–1140,1220–1254

**Commits** · `4f1a01cc0`

- SpanDisiPriorityQueue.java L97 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanDisiPriorityQueue.java#L97`) · M33826, M33827, M33828, M33829, M33830, M33831, M33832

<a id="pqueries24-span-wrapper"></a>
## Span wrapper

Initial doc minus one, match and miss sentinels minus two. Child methods supply approximation.

Parallel arrays replace wrapper links.

**Compared paths** · SpanDisiWrapper.java:45–61 and spans/mod.rs:1031–1095

**Commits** · `4f1a01cc0`

- SpanDisiWrapper.java L45 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanDisiWrapper.java#L45`) · M33833

<a id="pqueries24-span-approx"></a>
## Span approx

Sum costs with wrapping arithmetic. Advance all roots on current doc or below target.

Heap repairs logarithmic per advanced child. Distinct from compact disjunction.

**Compared paths** · SpanDisjunctionDISIApproximation.java:33–73 and spans/mod.rs:1051–1095,1220–1254

**Commits** · `4f1a01cc0`

- SpanDisjunctionDISIApproximation.java L33 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanDisjunctionDISIApproximation.java#L33`) · M33834, M33835, M33836, M33837, M33838

<a id="pqueries24-first-end"></a>
## First end

Stop at start reaching limit, accept end at or below limit, otherwise continue.

Relies on ordered starts.

**Compared paths** · SpanFirstQuery.java:33–55 and spans/mod.rs:1469–1495,1649,2018,2398

**Commits** · `4f1a01cc0`

- SpanFirstQuery.java L33 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanFirstQuery.java#L33`) · M33839, M33840, M33841

<a id="pqueries24-wrapper-selection"></a>
## Wrapper selection

Preserve top size for three top variants and otherwise expand all. Reject unrewritten execution.

Java separately exposes wrapper rewrite selection. Rust reads wrapped configuration.

**Compared paths** · SpanMultiTermQueryWrapper.java:65–104 and spans/mod.rs:1703,2112–2134,2354–2362

**Commits** · `aa6b74bca`

- SpanMultiTermQueryWrapper.java L65 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanMultiTermQueryWrapper.java#L65`) · M33842, M33843, M33844, M33845, M33846, M33847, M33848

<a id="pqueries24-wrapper-view"></a>
## Wrapper view

Render wrapped source and visit as MUST after field acceptance. Source stored by value.

Surface differs for custom rewrite identity and formatting.

**Compared paths** · SpanMultiTermQueryWrapper.java:106–139 and spans/mod.rs:2411–2438 and query_visitor.spans/rs.rs:700–714

**Commits** · `4f1a01cc0`

- SpanMultiTermQueryWrapper.java L106 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanMultiTermQueryWrapper.java#L106`) · M33849, M33850, M33851, M33852, M33853

<a id="pqueries24-wrapper-all"></a>
## Wrapper all

Deduplicate by sorted bytes, ignore boosts, build term OR. Check nested limit during insertion.

Tree holds distinct keys until conversion. Java carries states. See EX169 for empty expansions.

**Compared paths** · SpanMultiTermQueryWrapper.java:143–189 and spans/mod.rs:2320–2377

**Commits** · `aa6b74bca`

- SpanMultiTermQueryWrapper.java L143 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanMultiTermQueryWrapper.java#L143`) · M33854, M33855, M33856, M33857, M33858, M33859

<a id="pqueries24-wrapper-top"></a>
## Wrapper top

Equal boosts permit byte selection. Stop sorted leaf when next key cannot beat retained maximum. Limit tree to k keys.

Bound concerns retained keys, not leaf count. No fuzzy variable boosts in this source enum. Java delegates rewrite identity.

**Compared paths** · SpanMultiTermQueryWrapper.java:205–254 and spans/mod.rs:2320–2377 and extended_query.spans/rs.rs:597–606

**Commits** · `774c47c43`

- SpanMultiTermQueryWrapper.java L205 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanMultiTermQueryWrapper.java#L205`) · M33860, M33861, M33862, M33863, M33864, M33865, M33866, M33867, M33868

<a id="pqueries24-frequent-score-input"></a>
## Frequent score input

Represent candidate by field, bytes, document and total frequencies. Default score based on document frequency.

Scalar statistics replace TermStates for scoring.

**Compared paths** · SpanMultiTermQueryWrapper.java:281–284,301–303 and spans/frequent_terms.rs:1–100

**Commits** · `847767c22`

- SpanMultiTermQueryWrapper.java L281 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanMultiTermQueryWrapper.java#L281`) · M33869, M33870

