# Weight construction, boosts and Boolean composition

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="build-leaf_norms_stats"></a>
## Leaf norms stats

Java supplies searcher statistics and leaf norms to scoring. Rust first tries an explicit cursor, then the leaf reader with a global average. Statistics prefer global values when supplied. The context builders borrow scoring inputs and derive a separate context for spans.

Local statistics are a fallback. Cross-leaf comparisons need global inputs. Span enumeration drops live filtering and score state at this layer.

**Compared paths** · TermQuery.TermWeight, PhraseQuery.createWeight ↔ exec/build.rs:30–151

**Commits** · `3fc5f8940`, `597aa222e`, `4c5e67d72`, `65887edd6`

- build.rs L30 (`crates/lucene-search/src/exec/build.rs#L30`) · M74193, M74195, M74196, M74197, M74198

<a id="build-instrumentation"></a>
## Instrumentation

Construction wraps the inner dispatcher with profiling and conditionally installs assertion checks. The assertion switch is conditional on build configuration.

A wrapper can change the selected implementation. The ordinary and profiled allocation paths require separate accounting.

**Compared paths** · Weight.scorerSupplier ↔ exec/build.rs:156–181, exec/profile.rs

**Commits** · `4c1acbcf1`, `24f584a52`

- build.rs L156 (`crates/lucene-search/src/exec/build.rs#L156`) · M74199, M74200

<a id="build-expansion_and_points"></a>
## Expansion and points

The expansion classifier restricts constant-score handling to recognized kinds. The points branch checks metadata, distinguishes absence, and can bypass enumeration for a covering one-dimensional range. Other ranges build a document iterator, wrapping a constant only if scoring.

Missing context can use materialization. Metadata shortcuts depend on dimensionality and field coverage.

**Compared paths** · PointRangeQuery.scorerSupplier ↔ exec/build.rs:397–470

**Commits** · `35fed5e71`, `6c3eb8f69`

- build.rs L397 (`crates/lucene-search/src/exec/build.rs#L397`) · M74202, M74203

<a id="build-custom_phrase"></a>
## Custom phrase

Both gather statistics and require positions to score. Rust probes each term before opening lazy postings. The custom similarity uses the lazy path with document input and no singleton term. Otherwise matching frequencies are materialized. Absent norms use the unit fallback.

Per-term setup is linear in phrase length excluding seeks. One singleton changes the path for every other term.

**Compared paths** · PhraseQuery.java:520–548 ↔ exec/build.rs:597–683

**Commits** · `65887edd6`

- build.rs L597 (`crates/lucene-search/src/exec/build.rs#L597`) · M74206

<a id="build-boost_input"></a>
## Boost input

Java validates the factor, stores the query and uses float bits for equality and hashing. Rust exposes a boxed clause and f32 with derived partial equality and direct public construction.

Valid finite nonnegative factors avoid NaN equality issues. See EX21 for domain differences.

**Compared paths** · BoostQuery.java:38–72 ↔ query.rs:2420–2433

**Commits** · `27dcac4d7`

- BoostQuery.java L38 (`java/core/src/java/org/apache/lucene/search/BoostQuery.java#L38`) · M19352, M19353, M19354, M19355, M19356, M19357
- query.rs L2428 (`crates/lucene-search/src/query.rs#L2428`) · M79123

<a id="build-boost_reduction"></a>
## Boost reduction

Java rewrites the child, folds boosts and passes the product into weight construction. Visiting follows a required child. Rendering labels the factor. Rust can fold at rewrite or walk a raw chain from the inside out during execution.

The latter preserves multiplication order using constant auxiliary space and repeats prefix traversals. Rendering and visiting here are Java contracts only.

**Compared paths** · BoostQuery.java:74–124 ↔ query.rs:852–866, exec/build.rs:690–717

**Commits** · `27dcac4d7`, `968b31de4`

- BoostQuery.java L74 (`java/core/src/java/org/apache/lucene/search/BoostQuery.java#L74`) · M19358, M19359, M19360, M19361
- build.rs L690 (`crates/lucene-search/src/exec/build.rs#L690`) · M74207

<a id="build-term_specialization"></a>
## Term specialization

Rust recognizes a term, supported boosts, a constant over a term, or a document similarity reducible to one term without filter or fallback. The custom leg chooses postings flags by mode and requires compatible input. Saved state distinguishes a known miss from a fresh seek.

SimpleText and unavailable lazy inputs can force another path. The saved state affects seek cost, not term frequency.

**Compared paths** · TermQuery.TermWeight ↔ exec/build.rs:735–823

**Commits** · `2394df213`, `e8cd4b8fa`

- build.rs L735 (`crates/lucene-search/src/exec/build.rs#L735`) · M74208, M74209, M74210

<a id="build-child_representation"></a>
## Child representation

Java delays scorer resolution through suppliers. Rust stores a concrete term leg, term sum or general scorer and converts on demand with level information. Cost can sum across the leg vector with saturation. Ordinary child construction delegates without a lead estimate.

A vector sum has linear cost in its legs. The concrete form is restricted to compatible children.

**Compared paths** · BooleanScorerSupplier.get, opt ↔ exec/build.rs:910–970

**Commits** · `a3e670e82`, `2181828bc`

- build.rs L910 (`crates/lucene-search/src/exec/build.rs#L910`) · M74212, M74213, M74214, M74215, M74216, M74217, M74218

<a id="build-lead_dispatch"></a>
## Lead dispatch

Java gives suppliers a lead cost, default bulk adapter and optional top-level notification. Rust recognizes plain terms through boosts or a direct constant and explicitly passes the lead estimate to a direct IndexOrDocValues child. Other variants use normal construction.

Wrapper recognition matters. An unrecognized shape does not receive that estimate from this branch.

**Compared paths** · ScorerSupplier.java:37–64 ↔ exec/build.rs:973–1015

**Commits** · `1ed26e29b`, `a3e670e82`

- build.rs L973 (`crates/lucene-search/src/exec/build.rs#L973`) · M74219, M74220, M74221
- ScorerSupplier.java L37 (`java/core/src/java/org/apache/lucene/search/ScorerSupplier.java#L37`) · M21220, M21221, M21222, M21223

<a id="build-sorted_run"></a>
## Sorted run

The Rust specialization requires a compatible leading sort field, binary postings and no blocks. After first ID f, it checks f+df, advances to the proposed last ID and verifies exhaustion. Strictly increasing unique postings then prove every slot in the proposed interval is occupied.

This proof concerns raw postings, before deletions. Multivalued sort metadata alone cannot establish the property. Failed probes can add a seek and advance.

**Compared paths** · TermQuery postings ↔ exec/build.rs:1324–1373

**Commits** · `e8cd4b8fa`

- build.rs L1324 (`crates/lucene-search/src/exec/build.rs#L1324`) · M74223

<a id="build-materialization"></a>
## Materialization

The generic adapter builds matching IDs and, when needed, an independent score mapping with boost handling. A Java supplier can instead expose a cursor.

Storage grows with materialized hits. A zero-hit branch can avoid the scoring pass. Specialized lazy branches have different costs.

**Compared paths** · Weight.scorer ↔ exec/build.rs:1458–1495

**Commits** · `a3e670e82`

- build.rs L1458 (`crates/lucene-search/src/exec/build.rs#L1458`) · M74225

<a id="build-supplier_setup"></a>
## Supplier setup

Java pairs weights with clauses and rejects unsimplified inputs. It caches a cost based on the cheapest required input and the cheapest optional inputs needed to bound votes. A lone scoring child can receive top-level notification and bulk creation can fall back to the default adapter. Rust builds grouped children and calculates the bound during composition.

Simplification changes the surviving child count. Initial query width alone does not predict top-level propagation.

**Compared paths** · BooleanScorerSupplier.java:41–128,175–185, BooleanWeight.java:40–43 ↔ exec/build.rs:1065–1307,1587–1680

**Commits** · `e9d673cb5`, `a3e670e82`

- BooleanScorerSupplier.java L41 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L41`) · M19311, M19312, M19313, M19314, M19315, M19316, M19318
- BooleanWeight.java L40 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L40`) · M19336

<a id="build-boolean_tree"></a>
## Boolean tree

Rust distinguishes root, nested and already-built children. Composition collapses singletons, optionally preserves a nested term sum, computes lead cost and attaches exclusions to the required side of a mixed query. Positive minimum votes need conjunction with the optional scorer. Otherwise the optional side contributes score only.

Non-root TopScores with plain legs and at most one required vote admits the concrete sum. Filter-only TopScores uses a constant zero.

**Compared paths** · BooleanWeight.java:289–316, BooleanScorerSupplier.java:130–185 ↔ exec/build.rs:1502–1680

**Commits** · `72afa2036`, `2181828bc`, `a3e670e82`

- build.rs L1502 (`crates/lucene-search/src/exec/build.rs#L1502`) · M74226, M74227, M74228, M74229, M74230

<a id="build-required_excluded"></a>
## Required excluded

Both can give a lone filter zero score and maximum score. Multiple top-level scoring MUST children allow block-max conjunction. Rust also keeps compatible term children concrete on a regular conjunction. Multiple prohibitions are combined into one disjunction before exclusion.

Scores are combined only from scoring children. No prohibited clause means no exclusion wrapper.

**Compared paths** · BooleanScorerSupplier.java:454–462,486–551 ↔ exec/build.rs:1683–1747

**Commits** · `a3e670e82`, `2181828bc`

- build.rs L1683 (`crates/lucene-search/src/exec/build.rs#L1683`) · M74231, M74232
- BooleanScorerSupplier.java L454 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L454`) · M19329, M19330, M19331, M19332, M19333, M19334

<a id="build-disable_scoring"></a>
## Disable scoring

Java replaces the scorer visible to the collector with a zero scorer, forwards single documents and streams, and delegates cost. Rust expresses score suppression through mode selection or a zero wrapper.

This review covers the filter contract. Delegated stream handling can differ by concrete collector.

**Compared paths** · BooleanScorerSupplier.java:258–292 ↔ exec/build.rs:1669–1703, exec/bulk.rs

**Commits** · `a3e670e82`, `72afa2036`

- BooleanScorerSupplier.java L258 (`java/core/src/java/org/apache/lucene/search/BooleanScorerSupplier.java#L258`) · M19320, M19321, M19322, M19323, M19324, M19325

<a id="build-explain"></a>
## Explain

Both collect child details and distinguish failed constraints, missing positives, insufficient optional matches and success. Java uses the final scorer for the successful value. Rust rebuilds a scorer with the effective mode, advances exactly and uses its result when present, with the accumulated sum as fallback.

This can build a fresh scorer tree for one explained document. Tests of floating-point parity would need to exercise the fallback separately.

**Compared paths** · BooleanWeight.java:64–131 ↔ explain.rs:1495–1699

**Commits** · `7a12cb212`, `af844b272`

- BooleanWeight.java L64 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L64`) · M19338
- explain.rs L1495 (`crates/lucene-search/src/explain.rs#L1495`) · M75892, M75893

<a id="build-matches"></a>
## Matches

Java iterates the original clauses. Rust checks prohibitions first, then required clauses and matching optional clauses. It rejects a missing requirement or insufficient votes before amalgamation.

Short-circuit order can change work and the first error observed. Child match objects live until amalgamation.

**Compared paths** · BooleanWeight.java:133–164 ↔ matches.rs:1029–1060

**Commits** · `4f0de322b`

- BooleanWeight.java L133 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L133`) · M19339
- matches.rs L1029 (`crates/lucene-search/src/matches.rs#L1029`) · M78239

<a id="build-count"></a>
## Count

Java combines count metadata conservatively. A conjunction can tolerate one partial count, an optional union can be resolved by a full match, and a complete positive side admits a complement. Rust uses shape-specific count plans, metadata and collection fallback.

Unknown does not mean zero. A fallback can visit postings where metadata suffices in another plan.

**Compared paths** · BooleanWeight.java:166–270 ↔ weight_count.rs:688, lib.rs:2318–2417

**Commits** · `170fa36f9`, `0ed2584b6`

- BooleanWeight.java L166 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L166`) · M19340, M19341, M19342

<a id="build-cacheability"></a>
## Cacheability

Both reject wide Boolean inputs above the rewrite threshold of 16 and require cacheable children.

This bounds the child checks on the accepted path. Actual cache admission has additional gates.

**Compared paths** · BooleanWeight.java:272–286 ↔ segment_cacheable.rs:39

**Commits** · `7995cf37d`

- BooleanWeight.java L272 (`java/core/src/java/org/apache/lucene/search/BooleanWeight.java#L272`) · M19343

<a id="build-weight_contract"></a>
## Weight contract

Java stores the parent query and exposes an explanation contract. Default matching advances and confirms two-phase candidates. Ordinary scoring asks for an unrestricted lead, bulk also marks the top-level scorer, unknown count returns minus one. The default supplier returns its held scorer and delegates iterator cost.

Rust distributes these roles across build, bulk, match and count entry points. A Java default does not establish which implementation a specialized query uses.

**Compared paths** · Weight.java:63–222 ↔ exec/build.rs:156, exec/bulk.rs:978, matches.rs:1029, weight_count.rs

**Commits** · `a3e670e82`, `4f0de322b`

- Weight.java L63 (`java/core/src/java/org/apache/lucene/search/Weight.java#L63`) · M21859, M21860, M21861, M21862, M21863, M21864, M21865, M21866, M21867, M21868, M21869

<a id="build-default_bulk"></a>
## Default bulk

Java caches the iterator and optional second phase, advances to the minimum and dispatches four loops by competitive iterator and confirmation. Live filtering precedes confirmation. The return cursor supports a later range. Rust splits general scoring from competitive field walks.

The cost comes from the approximation. A competitive cursor can skip work even when that estimate is unchanged.

**Compared paths** · Weight.java:236–366 ↔ exec/bulk.rs:978, top_field/walk.rs

**Commits** · `a3e670e82`, `72afa2036`

- Weight.java L236 (`java/core/src/java/org/apache/lucene/search/Weight.java#L236`) · M21870, M21871, M21872, M21873, M21874, M21875, M21876

