# Interval query and score functions

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries15-interval_builder_combine"></a>
## Interval builder combine

Both reduce zero or one source, select a phrase for ordered zero gaps, otherwise build ordered or unordered conjunctions and optionally constrain gaps. Rust additionally supports unordered no overlap via a pairwise fold.

The additional mode caps the fold at eleven sources due to duplication. Pairwise costs are specific to that mode.

**Compared paths** · IntervalBuilder.java:131–149 vs intervals/builder.rs:109–114,139–184

**Commits** · `e6a886daa`, `8caa14ffc`, `d738eacf3`

- IntervalBuilder.java L131 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalBuilder.java#L131`) · M33148

<a id="pqueries15-interval_builder_positions"></a>
## Interval builder positions

Each token yields copied term bytes. Position increments above one extend the following term backwards by the gap. Stacked terms form a disjunction before extension and combination.

Linear token traversal plus costs of synonym deduplication and final composition. Rust reads from buffered attributes.

**Compared paths** · IntervalBuilder.java:151–199 vs intervals/builder.rs:84–106,186–237

**Commits** · `e6a886daa`, `8caa14ffc`

- IntervalBuilder.java L151 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalBuilder.java#L151`) · M33149, M33150, M33151

<a id="pqueries15-interval_builder_graph"></a>
## Interval builder graph

Both split graphs at articulation points, convert side paths to phrases, apply a per-section clause count check and append simple terms elsewhere. Rust obtains a collection of streams before iterating it.

Work and storage depend on paths per section. Java uses a path iterator and Rust checks output count after requesting finite strings.

**Compared paths** · IntervalBuilder.java:201–237 vs intervals/builder.rs:239–275

**Commits** · `e6a886daa`

- IntervalBuilder.java L201 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalBuilder.java#L201`) · M33152

<a id="pqueries15-interval_filter_cursor"></a>
## Interval filter cursor

Both hold an inner iterator and forward current document, document movement, cost, start, end, gaps and match cost. Rust binds an acceptance strategy when constructing the wrapper.

Constant wrapper work per delegation. Reported cost comes from the inner cursor.

**Compared paths** · IntervalFilter.java:32–74 vs intervals/iterators.rs:1865–1886,1905–1926,1935–1937

**Commits** · `e6a886daa`, `8b9f839a0`

- IntervalFilter.java L32 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalFilter.java#L32`) · M33153, M33154, M33155, M33156, M33157, M33158, M33159, M33160, M33161

<a id="pqueries15-interval_filter_accept"></a>
## Interval filter accept

Iterate until an accepted interval or exhaustion without calling the predicate on the sentinel. Rust dispatches to maximum gaps, inclusive width or a script callback.

Each rejected interval still incurs traversal and predicate work.

**Compared paths** · IntervalFilter.java:79–88 vs intervals/iterators.rs:1888–1903,1927–1934

**Commits** · `e6a886daa`, `8b9f839a0`

- IntervalFilter.java L79 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalFilter.java#L79`) · M33162, M33163

<a id="pqueries15-interval_iterator_contract"></a>
## Interval iterator contract

Both expose current bounds, immediate gaps, interval stepping and match cost. Width is end minus start plus one with Java integer wrapping. Rust Debug prints the Java cursor form.

Bounds have unpositioned and exhausted sentinel states. Concrete iterator implementations determine traversal work.

**Compared paths** · IntervalIterator.java:52–101 vs intervals/iterators.rs:19–68,90–94

**Commits** · `e6a886daa`, `2507b57b2`

- IntervalIterator.java L52 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalIterator.java#L52`) · M33164, M33165, M33166, M33167, M33168, M33169, M33170

<a id="pqueries15-interval_match_first"></a>
## Interval match first

Both require the target document and an initial interval, cache that first result for next and advance on later requests. Rust callers pass an already resolved shared source.

First-result search may traverse multiple intervals. An empty iterator produces no match object.

**Compared paths** · IntervalMatches.java:26–48 vs intervals/matches.rs:353–368,395–409

**Commits** · `e6a886daa`

- IntervalMatches.java L26 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalMatches.java#L26`) · M33171, M33172

<a id="pqueries15-interval_match_projection"></a>
## Interval match projection

Both delegate positions, gaps and width to the interval iterator and offsets, submatches and query to the original match source. Rust uses shared interior mutability and a fallible query accessor.

The wrapper retains both cursors. Offset and submatch availability depend on the source.

**Compared paths** · IntervalMatches.java:50–88 vs intervals/matches.rs:369–393

**Commits** · `e6a886daa`

- IntervalMatches.java L50 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalMatches.java#L50`) · M33173, M33174, M33175, M33176, M33177, M33178, M33179, M33180

<a id="pqueries15-interval_match_wrapper"></a>
## Interval match wrapper

Both wrap one document with unpositioned, iterating, interval-exhausted and document-exhausted states. Next document emits once, advance accepts only the exact document and cost estimates are one.

This adapter is specialized for single-document retrieval. The target comparison is equality.

**Compared paths** · IntervalMatches.java:99–103,144–192 vs intervals/matches.rs:265–314,340–351

**Commits** · `e6a886daa`

- IntervalMatches.java L99 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalMatches.java#L99`) · M33181, M33187, M33188, M33189, M33190, M33191

<a id="pqueries15-interval_match_inner_step"></a>
## Interval match inner step

Both read positions, gaps and width from the enclosed match iterator and switch to the interval sentinel when next fails. Java asserts the iteration state at the access boundary.

Gap and width are meaningful on a positioned interval. Cost follows the underlying match operation.

**Compared paths** · IntervalMatches.java:104–142 and IntervalMatchesIterator.java:35–42 vs intervals/matches.rs:37–51,315–339

**Commits** · `e6a886daa`

- IntervalMatches.java L104 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalMatches.java#L104`) · M33182, M33183, M33184, M33185, M33186
- IntervalMatchesIterator.java L35 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalMatchesIterator.java#L35`) · M33192, M33193

<a id="pqueries15-interval_query_construction"></a>
## Interval query construction

Both store the field and source, default to saturation at pivot one and provide pivot and exponent overloads. Field-relative rendering suppresses the matching field prefix. Rust owns its fields directly.

Ordinary constructors validate scoring inputs. Java keeps these properties private, while Rust exposes them.

**Compared paths** · IntervalQuery.java:71–119 vs intervals/mod.rs:1355–1362,1372–1424

**Commits** · `e6a886daa`

- IntervalQuery.java L71 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalQuery.java#L71`) · M33194, M33195, M33196, M33197, M33198, M33199

<a id="pqueries15-interval_query_identity"></a>
## Interval query identity

Equality and structural hashing in both implementations select field and interval source, omitting the score function. Comparing sources can require recursive traversal.

This key represents matching structure. Score parameters are separately consumed by scorers.

**Compared paths** · IntervalQuery.java:134–146 vs intervals/mod.rs:1364–1370 and query/partial.rs:227–230

**Commits** · `e6a886daa`, `3f59e1f06`

- IntervalQuery.java L134 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalQuery.java#L134`) · M33202, M33203

<a id="pqueries15-interval_query_binding"></a>
## Interval query binding

Both bind the boost and construct a scorer from available intervals, minimum extent and score function. Rust chooses a specialized root iterator where possible and reports ordinary interval clauses cacheable.

A missing iterator yields no scorer. Cacheability does not imply admission.

**Compared paths** · IntervalQuery.java:121–125,152–155,188–202 vs exec/intervals.rs:26–37,89–113 and segment_cacheable.rs:57–95

**Commits** · `e6a886daa`, `80d7887d5`, `e54b44e37`

- IntervalQuery.java L121 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalQuery.java#L121`) · M33200, M33204, M33208, M33209

<a id="pqueries15-interval_query_visitor"></a>
## Interval query visitor

Java checks field acceptance before visiting the source tree. Rust routes interval clauses through the generic extended leaf callback.

Visitor work and term visibility depend on whether the children are traversed.

**Compared paths** · IntervalQuery.java:127–132 vs query_visitor.rs:509–585

**Commits** · `e6a886daa`, `2e0ed42ae`

- IntervalQuery.java L127 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalQuery.java#L127`) · M33201

<a id="pqueries15-interval_query_explain"></a>
## Interval query explain

Both advance to an exact match and explain the accumulated sloppy frequency with the selected function. Rust explicitly confirms approximation candidates and sums reciprocal excess width through the iterator.

A miss can require further confirmation work. A hit consumes the document’s intervals.

**Compared paths** · IntervalQuery.java:157–168 vs exec/intervals.rs:39–54,115–137 and intervals/iterators.rs:46–60

**Commits** · `e6a886daa`, `2507b57b2`

- IntervalQuery.java L157 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalQuery.java#L157`) · M33205

<a id="pqueries15-interval_query_matches"></a>
## Interval query matches

Both produce field-scoped matches and expose a top-level query in the iterator. Java constructs a fresh query from field and source. Rust gathers occurrences, captures a source clone and shares the original clause copy.

Projection cost depends on query size and stored occurrences. The constructor used by Java has default scoring parameters.

**Compared paths** · IntervalQuery.java:170–186 vs matches.rs:597–598 and intervals/matches.rs:61–88,1310–1337

**Commits** · `e6a886daa`

- IntervalQuery.java L170 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalQuery.java#L170`) · M33206, M33207

<a id="pqueries15-interval_function_factories"></a>
## Interval function factories

Both require positive finite pivot and exponent in factories and cache a double-precision power of the pivot for sigmoid. Rust stores the parameters in enum variants.

Checks apply to the arguments, independently of the numerical range of the power result.

**Compared paths** · IntervalScoreFunction.java:26–41,60–62,114–118 vs intervals/mod.rs:1252–1292

**Commits** · `e6a886daa`

- IntervalScoreFunction.java L26 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScoreFunction.java#L26`) · M33210, M33211, M33217, M33224

<a id="pqueries15-interval_function_interface"></a>
## Interval function interface

Java defines scorer, explanation, equality, hash and string hooks. Rust dispatches scoring and explanation on the enum and derives structural PartialEq and Debug.

The Rust score enum itself has no equivalent standalone Java hash or display contract.

**Compared paths** · IntervalScoreFunction.java:43–54 vs intervals/mod.rs:1252–1259,1294–1316

**Commits** · `e6a886daa`

- IntervalScoreFunction.java L43 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScoreFunction.java#L43`) · M33212, M33213, M33214, M33215, M33216

<a id="pqueries15-interval_saturation_eval"></a>
## Interval saturation eval

Both compute weight times one minus pivot divided by pivot plus frequency in float precision. The explanation repeats the same score with weight, pivot and frequency details.

Constant arithmetic per score after frequency collection. The explanation includes the interval description.

**Compared paths** · IntervalScoreFunction.java:64–88 vs intervals/mod.rs:1294–1299,1307–1331

**Commits** · `e6a886daa`

- IntervalScoreFunction.java L64 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScoreFunction.java#L64`) · M33218, M33219, M33220

<a id="pqueries15-interval_saturation_identity"></a>
## Interval saturation identity

Java saturation identity, hash and string depend on the pivot. Rust derived enum equality and Debug carry the saturation tag and pivot.

Factory-built positive finite pivots avoid signed-zero and NaN comparison distinctions.

**Compared paths** · IntervalScoreFunction.java:90–106 vs intervals/mod.rs:1253–1258,1261–1271

**Commits** · `e6a886daa`

- IntervalScoreFunction.java L90 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScoreFunction.java#L90`) · M33221, M33222, M33223

<a id="pqueries15-interval_sigmoid_eval"></a>
## Interval sigmoid eval

Both raise frequency to the exponent and evaluate the complementary ratio with the stored pivot power in double precision, narrowing to float. The explanation adds the exponent to weight, pivot and frequency details.

One frequency power per evaluation. Extreme powers depend on floating-point limits. The public Rust enum stores both the displayed pivot and its power.

**Compared paths** · IntervalScoreFunction.java:120–147 vs intervals/mod.rs:1294–1304,1332–1351

**Commits** · `e6a886daa`

- IntervalScoreFunction.java L120 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalScoreFunction.java#L120`) · M33225, M33226, M33227

