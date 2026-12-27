# Interval matches, expansion and filters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries14-or-exhausted"></a>
## Or exhausted

Exhaustion yields maximal bounds and repeated next returns end sentinel.

Rust uses enum state with inactive gaps zero. Java sentinel rejects gaps and has own zero cost.

**Compared paths** · DisjunctionIntervalsSource.java:347–370 and intervals/iterators.rs:881–888,994–1058

**Commits** · `e6a886daa`

- DisjunctionIntervalsSource.java L347 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L347`) · M33068, M33069, M33070, M33071, M33072

<a id="pqueries14-or-matches"></a>
## Or matches

Position, gaps and width from interval heap. Child supplies offsets, submatches and query. Rust direct child index avoids scanning Java iterator identities per lookup.

Only active matches compared. Inactive metadata has defensive fallbacks.

**Compared paths** · DisjunctionIntervalsSource.java:377–424 and intervals/matches.rs:618–665 intervals/iterators.rs:963–970

**Commits** · `e6a886daa`, `f68e9613f`

- DisjunctionIntervalsSource.java L377 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L377`) · M33073, M33074, M33075, M33076, M33077, M33078, M33079, M33080, M33081

<a id="pqueries14-pull-product"></a>
## Pull product

Append singleton to each prefix else build Cartesian product in disjunct-major order after size check. Rust saturates count multiplication.

Rust uses fixed limit versus Java configurable count. EX167 covers deep copies.

**Compared paths** · Disjunctions.java:33–62 and intervals/mod.rs:724–755

**Commits** · `e6a886daa`

- Disjunctions.java L33 (`java/queries/src/java/org/apache/lucene/queries/intervals/Disjunctions.java#L33`) · M33082

<a id="pqueries14-pull-single"></a>
## Pull single

Group extent-one disjuncts first, append others and map unary function independently.

No product guard on this route. See EX459 for negative containment.

**Compared paths** · Disjunctions.java:66–95 and intervals/mod.rs:704–722,757–767

**Commits** · `e6a886daa`

- Disjunctions.java L66 (`java/queries/src/java/org/apache/lucene/queries/intervals/Disjunctions.java#L66`) · M33083, M33084

<a id="pqueries14-extend-bounds"></a>
## Extend bounds

Gate on positioned flag. Preserve exhaustion and clamp start at zero. Wrap added end then cap negative or sentinel at maximum minus one. Delegate gaps.

Mirrors Java int arithmetic.

**Compared paths** · ExtendedIntervalIterator.java:46–91 and intervals/iterators.rs:2057–2074,2091–2129

**Commits** · `e6a886daa`

- ExtendedIntervalIterator.java L46 (`java/queries/src/java/org/apache/lucene/queries/intervals/ExtendedIntervalIterator.java#L46`) · M33085, M33086, M33087, M33088, M33089

<a id="pqueries14-extend-doc"></a>
## Extend doc

Delegate cost, match cost and document ID. Reset position flag before next or advance.

Constant state.

**Compared paths** · ExtendedIntervalIterator.java:93–118 and intervals/iterators.rs:2076–2091,2130–2133

**Commits** · `e6a886daa`

- ExtendedIntervalIterator.java L93 (`java/queries/src/java/org/apache/lucene/queries/intervals/ExtendedIntervalIterator.java#L93`) · M33090, M33091, M33092, M33093, M33094

<a id="pqueries14-extend-open"></a>
## Extend open

Store child and both adjustments. Absent child stays absent, otherwise wrap.

One wrapper.

**Compared paths** · ExtendedIntervalsSource.java:36–49 and intervals/mod.rs:992–998 intervals/iterators.rs:2465–2471

**Commits** · `e6a886daa`

- ExtendedIntervalsSource.java L36 (`java/queries/src/java/org/apache/lucene/queries/intervals/ExtendedIntervalsSource.java#L36`) · M33095, M33096

<a id="pqueries14-extend-match"></a>
## Extend match

Hide both offsets as minus one. Delegate movement, positions, gaps, width, query and submatches through inner view then apply extended iterator.

Offset suppression is intentional in Java too.

**Compared paths** · ExtendedIntervalsSource.java:51–118 and intervals/matches.rs:1062–1077,1212–1249

**Commits** · `e6a886daa`

- ExtendedIntervalsSource.java L51 (`java/queries/src/java/org/apache/lucene/queries/intervals/ExtendedIntervalsSource.java#L51`) · M33097, M33098, M33099, M33100, M33101, M33102, M33103, M33104, M33105, M33106

<a id="pqueries14-extend-meta"></a>
## Extend meta

Wrap extent and saturate negative result. Map pulled children, retain self if empty. Compare both adjustments and source, render EXTEND.

EX179 visitor gap. EX167 covers vector duplicate checks.

**Compared paths** · ExtendedIntervalsSource.java:120–161 and intervals/mod.rs:364–374,516–522,578–591,639–661

**Commits** · `e6a886daa`

- ExtendedIntervalsSource.java L120 (`java/queries/src/java/org/apache/lucene/queries/intervals/ExtendedIntervalsSource.java#L120`) · M33107, M33108, M33109, M33110, M33111, M33112

<a id="pqueries14-max-gaps"></a>
## Max gaps

Pull alternatives before wrapping each and OR them. Require gaps at most configured threshold.

Distinct from post-OR width filtering.

**Compared paths** · FilteredIntervalsSource.java:31–50 and intervals/mod.rs:979–990 intervals/iterators.rs:1881–1890

**Commits** · `e6a886daa`

- FilteredIntervalsSource.java L31 (`java/queries/src/java/org/apache/lucene/queries/intervals/FilteredIntervalsSource.java#L31`) · M33113, M33114, M33115

<a id="pqueries14-max-width"></a>
## Max width

Wrap immediately and support later unary pull-up. Test inclusive width via wrapping subtraction and addition.

Matches Java arithmetic.

**Compared paths** · FilteredIntervalsSource.java:53–74 and intervals/mod.rs:629–638,970–976 intervals/iterators.rs:1891–1896

**Commits** · `e6a886daa`

- FilteredIntervalsSource.java L53 (`java/queries/src/java/org/apache/lucene/queries/intervals/FilteredIntervalsSource.java#L53`) · M33116, M33117, M33118, M33119

<a id="pqueries14-filter-open"></a>
## Filter open

Skip missing child. Loop until accepted or exhausted. Reuse filter on wrapped matches, preserving metadata.

Rust enum and optional script replace abstract callback.

**Compared paths** · FilteredIntervalsSource.java:86–125 and intervals/iterators.rs:1878–1940,2461–2464 intervals/matches.rs:1054–1061

**Commits** · `e6a886daa`, `8b9f839a0`

- FilteredIntervalsSource.java L86 (`java/queries/src/java/org/apache/lucene/queries/intervals/FilteredIntervalsSource.java#L86`) · M33120, M33121, M33122, M33123, M33124, M33125

<a id="pqueries14-filter-meta"></a>
## Filter meta

Inherit extent. Default pull-up retains wrapper. Built-ins compare kind, threshold and child. Scripts compare name and child.

Java uses filter name and child. EX179 visitor gap.

**Compared paths** · FilteredIntervalsSource.java:127–158 and intervals/mod.rs:197–205,354–363,511–515,577,629–638

**Commits** · `e6a886daa`, `8b9f839a0`

- FilteredIntervalsSource.java L127 (`java/queries/src/java/org/apache/lucene/queries/intervals/FilteredIntervalsSource.java#L127`) · M33126, M33127, M33128, M33129, M33130, M33131

<a id="pqueries14-filter-pair"></a>
## Filter pair

Two-child conjunction primes right interval. Expose left bounds while right available else end sentinel. Delegate gaps to left.

Constant additional state.

**Compared paths** · FilteringIntervalIterator.java:30–60 and intervals/iterators.rs:1476–1502,1549–1567

**Commits** · `e6a886daa`, `2f17d2e7f`

- FilteringIntervalIterator.java L30 (`java/queries/src/java/org/apache/lucene/queries/intervals/FilteringIntervalIterator.java#L30`) · M33132, M33133, M33134, M33135, M33136

<a id="pqueries14-fixed-dispatch"></a>
## Fixed dispatch

Override incoming field on ordinary and match execution, including gather. Preserve child extent.

EX179 covers visitor traversal.

**Compared paths** · FixedFieldIntervalsSource.java:33–57 and intervals/iterators.rs:2477 intervals/matches.rs:937,1022 intervals/mod.rs:592

**Commits** · `e6a886daa`

- FixedFieldIntervalsSource.java L33 (`java/queries/src/java/org/apache/lucene/queries/intervals/FixedFieldIntervalsSource.java#L33`) · M33137, M33138, M33139, M33140, M33141

<a id="pqueries14-fixed-meta"></a>
## Fixed meta

Keep singleton wrapper, otherwise map field over alternatives and deduplicate. Compare field plus source and render FIELD.

Rust clones field into branches.

**Compared paths** · FixedFieldIntervalsSource.java:59–86 and intervals/mod.rs:386–394,528,662–679

**Commits** · `e6a886daa`

- FixedFieldIntervalsSource.java L59 (`java/queries/src/java/org/apache/lucene/queries/intervals/FixedFieldIntervalsSource.java#L59`) · M33142, M33143, M33144, M33145

<a id="pqueries14-analyze"></a>
## Analyze

Read stream into tokens and inspect zero increments and multi-position lengths. Choose empty, singleton byte copy, graph, synonym or simple path in order.

Rust token type exposes term bytes directly. Java checks missing attribute. EX160 covers graph expansion.

**Compared paths** · IntervalBuilder.java:69–129 and intervals/builder.rs:35–105

**Commits** · `e6a886daa`, `8caa14ffc`, `d738eacf3`

- IntervalBuilder.java L69 (`java/queries/src/java/org/apache/lucene/queries/intervals/IntervalBuilder.java#L69`) · M33146, M33147

