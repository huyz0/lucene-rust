# Span weights, scoring and match inspection

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries27-pq27_scorer_view"></a>
## Pq27 scorer view

Carry the span iterator, optional similarity and norm cursor. Java exposes the same spans as an iterator and as a two-phase view. Rust forwards movement and confirmation separately with an exact advance or next adapter.

Movement cost depends on the child. Callers of the raw approximation still need confirmation where two-phase matching is enabled.

**Compared paths** · SpanScorer.java:44–68 ↔ exec/spans.rs:68–101,131–152,364–375 and exec/mod.rs:462–481

**Commits** · `4f1a01cc0`, `2507b57b2`, `80d7887d5`

- SpanScorer.java L44 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanScorer.java#L44`) · M34005, M34006, M34007, M34008, M34009

<a id="pqueries27-pq27_scorer_frequency"></a>
## Pq27 scorer frequency

Cache the frequency against the current document and compute it once on demand. Score dispatches to the current-document calculation after preparation. Explanations also consume the cached frequency.

The first call can traverse all spans. Repeated calls on the same doc reuse frequency but can recompute the similarity. The separate frequency loop declaration is outside this set.

**Compared paths** · SpanScorer.java:125–138,145–153 ↔ exec/spans.rs:101–114,153–171,513–515 and spans/mod.rs:1914–1923

**Commits** · `4f1a01cc0`, `2507b57b2`

- SpanScorer.java L126 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanScorer.java#L126`) · M34012, M34013, M34015

<a id="pqueries27-pq27_scorer_norm_bound"></a>
## Pq27 scorer norm bound

Read the current norm or substitute one. Pass frequency and norm to the similarity scorer. The maximum score for any range is positive infinity.

Java requires a scorer for the normal scored path. Rust maps a missing similarity to zero. No finite competitive bound follows from this method.

**Compared paths** · SpanScorer.java:74–81,140–143 ↔ exec/spans.rs:116–128,172–175

**Commits** · `4f1a01cc0`

- SpanScorer.java L74 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanScorer.java#L74`) · M34010, M34014

<a id="pqueries27-pq27_term_definition"></a>
## Pq27 term definition

Java retains a term plus optional expert-supplied TermStates and exposes both. Rust SpanNode::Term owns field and byte vector with a borrowed field accessor. Prepared reader states are a separate facility.

No caller-supplied state property on this node. Construction can move owned bytes, while conversion from borrowed data costs the term length.

**Compared paths** · SpanTermQuery.java:47–78 ↔ spans/mod.rs:1932–1935,1986–1993,2117–2125 and global_stats.rs:159–174

**Commits** · `4f1a01cc0`, `4cc060492`

- SpanTermQuery.java L47 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L47`) · M34016, M34017, M34018, M34019, M34020

<a id="pqueries27-pq27_term_weight"></a>
## Pq27 term weight

Java validates optional states against the top reader, builds as needed and records the term for parent weights. Rust collects the tree's terms for global statistics, then uses a sorted and deduplicated key vector for scoring inputs.

The Java unscored path can defer lookups. Global collection and leaf postings initialization in Rust are separate phases.

**Compared paths** · SpanTermQuery.java:80–95,113–119,126–129 and TermStates.java:96–122 ↔ multi_segment.rs:625–650,879–883,993–1003,exec/extended.rs:164,spans/mod.rs:1842–1854,exec/spans.rs:31–48

**Commits** · `4cc060492`, `4f1a01cc0`, `847767c22`

- SpanTermQuery.java L80 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L80`) · M34021, M34023, M34025

<a id="pqueries27-pq27_term_cache"></a>
## Pq27 term cache

Term spans over immutable postings are cacheable. Rust dispatches eligibility from the clause class rather than storing a method on each term weight.

Admission is a separate policy decision. A compound parent can impose further constraints.

**Compared paths** · SpanTermQuery.java:121–124 ↔ segment_cacheable.rs:38–40,57–58,94,108–110 and exec/build.rs:211–215

**Commits** · `e54b44e37`, `4f1a01cc0`

- SpanTermQuery.java L121 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L121`) · M34024

<a id="pqueries27-pq27_term_visit"></a>
## Pq27 term visit

Test the term field, then deliver one term to the visitor. Java passes the existing term and Rust constructs an owned field and byte vector.

The accepted path copies term bytes in Rust. Parent subvisitor routing is distinct from the leaf callback.

**Compared paths** · SpanTermQuery.java:97–102 ↔ query_visitor.rs:525–526,647–653

**Commits** · `2e0ed42ae`

- SpanTermQuery.java L97 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L97`) · M34022

<a id="pqueries27-pq27_term_open"></a>
## Pq27 term open

Return no spans for a missing term and require a positional field for present terms. Java restores the posting state and requests the required flags. Rust opens a lazy cursor for available document input and frequency above one, otherwise using a flat representation.

The representation affects setup and memory. Warm repeated lookups can reuse dictionary state. Payload streaming also depends on format and input availability.

**Compared paths** · SpanTermQuery.java:131–164 and TermStates.java:184–217 ↔ spans/mod.rs:375–423,exec/span.rs:87–113,196–201 and codecs/blocktree/positions.rs:12–32

**Commits** · `4f1a01cc0`, `f272cb854`, `2e2170b21`, `1d63ce32b`

- SpanTermQuery.java L131 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L131`) · M34026

<a id="pqueries27-pq27_term_cost"></a>
## Pq27 term cost

For positive document frequency compute 128 plus seven times the mean occurrences per matching doc in float arithmetic. Scale by four for the span position-cost estimate and retain document frequency as the document cost.

Constant arithmetic after statistics are available. This is a scheduling estimate, independent of observed gaps or payload sizes.

**Compared paths** · SpanTermQuery.java:162,171–175,186–193 ↔ spans/mod.rs:209–214,328–330,399–401,420–421

**Commits** · `4f1a01cc0`

- SpanTermQuery.java L186 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L186`) · M34027

<a id="pqueries27-pq27_term_render"></a>
## Pq27 term render

Java omits a matching default field prefix and renders text through Term. Rust Display emits field and lossy UTF-8 text. A separate bytes-to-hex helper also exists in the module.

Rendering is linear in input bytes. The Display interface has no explicit default-field parameter.

**Compared paths** · SpanTermQuery.java:195–201 and Term.java:100–124,183–186 ↔ spans/mod.rs:2377–2383,2453–2463,explain.rs:395

**Commits** · `4f1a01cc0`

- SpanTermQuery.java L195 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L195`) · M34028

<a id="pqueries27-pq27_term_equality"></a>
## Pq27 term equality

Compare by span term class or node variant plus field and term bytes. Java excludes reader-specific states. Structural indexing in Rust includes the term discriminant, field and bytes.

Content-sensitive work can scale with key size. Hash integers need not agree across languages.

**Compared paths** · SpanTermQuery.java:203–211 ↔ spans/mod.rs:1932–1935 and query/partial.rs:283,348–352

**Commits** · `4f1a01cc0`, `3f59e1f06`

- SpanTermQuery.java L203 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanTermQuery.java#L203`) · M34029, M34030

<a id="pqueries27-pq27_weight_postings"></a>
## Pq27 weight postings

Java orders three request levels and takes the stronger one. OFFSETS requests offsets plus payloads. Rust propagates a payload flag and requests complete occurrence details when match collection needs offsets.

The abstract flag method was reviewed as a contract. Reading offsets in Rust uses a separate path from position-only iteration.

**Compared paths** · SpanWeight.java:53–78 ↔ spans/mod.rs:279–302,402–404,1539–1554,1694–1700,exec/spans.rs:597–601,760–772

**Commits** · `4f1a01cc0`, `2e2170b21`, `f40842239`

- SpanWeight.java L55 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L55`) · M34031, M34032, M34033, M34034, M34035

<a id="pqueries27-pq27_weight_inputs"></a>
## Pq27 weight inputs

Collect positive-frequency term statistics and a collection for the query field, then construct a similarity scorer with the boost. Missing terms or field can leave the scorer absent. Java stores the result on the weight. Rust builds it on leaf scorer construction.

Rust key preparation sorts and deduplicates a vector. The actual scoring model is selected from the search context.

**Compared paths** · SpanWeight.java:94–134,217–219 ↔ exec/spans.rs:28–66,93–99,217–244 and exec/extended.rs:57–85

**Commits** · `4f1a01cc0`, `80d7887d5`, `847767c22`

- SpanWeight.java L94 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L94`) · M34036, M34037, M34045

<a id="pqueries27-pq27_weight_stats_fallback"></a>
## Pq27 weight stats fallback

Java can take per-counter maxima across distinct actual term fields when the advertised field has no collection statistics. A further fallback for overriding searchers uses maximum doc frequency and summed posting and token counts. Rust looks up a key for the advertised field, with leaf fallback and clamping of available counters.

The Java fallback scans the term-state map or term statistics. Rust's optional collection lookup and clamping apply to the selected entry.

**Compared paths** · SpanWeight.java:136–176 and IndexSearcher.java:1157–1171 ↔ exec/spans.rs:50–65,exec/extended.rs:57–85,global_stats.rs:41–49,301–303

**Commits** · `4f1a01cc0`, `847767c22`

- SpanWeight.java L136 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L136`) · M34038, M34039

<a id="pqueries27-pq27_weight_contracts"></a>
## Pq27 weight contracts

The two abstract hooks expose contributing term states and leaf spans. Rust walks node variants for weight terms and dispatches root iterator creation through a sink, with absence expressed by None.

Contract-level review. Implementations determine how many children contribute and how documents are confirmed.

**Compared paths** · SpanWeight.java:178–193 ↔ spans/mod.rs:1539–1554,1624–1648,1839–1861

**Commits** · `4f1a01cc0`, `80d7887d5`

- SpanWeight.java L183 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L183`) · M34040, M34041

<a id="pqueries27-pq27_weight_supplier"></a>
## Pq27 weight supplier

Java opens positional spans, obtains norms and wraps a prepared scorer whose supplier ignores lead cost and forwards iterator cost. Rust constructs an optional scorer directly. Common root spans use static dispatch, while payload scoring uses a separate builder.

Both can omit scoring for absent spans. The Rust dispatch also has a separate compact-pair eligibility check.

**Compared paths** · SpanWeight.java:195–214 ↔ exec/spans.rs:141–143,325–389 and spans/mod.rs:1583–1599

**Commits** · `4f1a01cc0`, `80d7887d5`

- SpanWeight.java L195 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L195`) · M34042, M34043, M34044

<a id="pqueries27-pq27_weight_explain"></a>
## Pq27 weight explain

Advance to the requested document with confirmation, return no match on failure and report zero when no similarity is available. For scores, expose phrase frequency and norm-based detail. Rust builds the default BM25 explanation locally and invokes custom similarity explain on other models.

The detailed formula path depends on norm availability. The scored and unscored builders are separate. Reconstructing statistics and frequency costs depend on terms and matches.

**Compared paths** · SpanWeight.java:221–255 ↔ exec/spans.rs:392–464,500–576 and explain.rs:629–634

**Commits** · `4f1a01cc0`, `1aef5b722`, `774c47c43`

- SpanWeight.java L221 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L221`) · M34046

<a id="pqueries27-pq27_matches_factory"></a>
## Pq27 matches factory

Resolve the weight query and field, require a confirmed match at the target and supply a field iterator. Java retains a positioned spans cursor. Rust walks all matching spans, records inclusive ends and shares a vector with the field supplier.

Storage scales with the number of recorded spans and collected terms. Multi-term rewriting inside the Rust leaf adapter sees the target segment.

**Compared paths** · SpanWeight.java:264–393 ↔ matches.rs:604–625,632–637,1068–1074,1129,1145–1155 and exec/spans.rs:740–790

**Commits** · `f40842239`, `38325150f`, `b9f8ad9a0`, `17879c70d`

- SpanWeight.java L264 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L264`) · M34047

<a id="pqueries27-pq27_matches_collect"></a>
## Pq27 matches collect

Each collected leaf contributes term, position and offsets. Reset between spans and stable-sort inner terms by position. Java reuses a record array grown to the exact high-water count. Rust pushes owned records and transfers the vector to each match.

Sorting is at most O(k log k) for k contributors. Java defers collection until needed. Rust stores each term query with the record. Confirmed by cache. First offset access on one 1024-term ordered near match grows Java storage one slot at a time at SpanWeight.java:284–286, copying 523776 references. Rust exec/spans.rs:603–611 uses amortized vector growth. Java can reuse the array. Rust still owns collected terms.

**Compared paths** · SpanWeight.java:275–299,386–390 ↔ exec/spans.rs:585–625,767–779 and spans/mod.rs:289–302

**Commits** · `f40842239`, `4f1a01cc0`

- SpanWeight.java L280 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L280`) · M34048, M34049, M34064

<a id="pqueries27-pq27_matches_position"></a>
## Pq27 matches position

Return the next match, expose its start and inclusive end, and report the enclosing weight query. Java converts the exclusive end at access time. Rust subtracts one when building the stored entry and advances by index.

Valid access follows a successful next. Rust iterator movement is constant once results are built.

**Compared paths** · SpanWeight.java:302–316,381–384 ↔ exec/spans.rs:627–656,688–690,774–778

**Commits** · `f40842239`

- SpanWeight.java L302 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L302`) · M34050, M34051, M34052, M34063

<a id="pqueries27-pq27_matches_offsets"></a>
## Pq27 matches offsets

Return the first inner term's start offset and the last one's end after ordering by position. Java triggers collection on the first offset request. Rust indexes the stored term list and falls back to minus one for absent offsets.

Endpoints derive from collected terms, which can include both contributors in containment. They are not independently computed extrema.

**Compared paths** · SpanWeight.java:318–332 ↔ exec/spans.rs:657–668,771–778

**Commits** · `f40842239`

- SpanWeight.java L318 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L318`) · M34053, M34054

<a id="pqueries27-pq27_matches_subiterator"></a>
## Pq27 matches subiterator

Construct a child cursor on contributing terms and advance one item at a time. Java captures the enclosing term array. Rust builds a vector of shared query references and four coordinates per term.

Rust construction scales with the term count on each request, then next is constant time. Java references the parent iterator's current collection.

**Compared paths** · SpanWeight.java:334–347,378–379 ↔ exec/spans.rs:669–687,693–718

**Commits** · `f40842239`

- SpanWeight.java L334 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L334`) · M34055, M34056

<a id="pqueries27-pq27_matches_subvalues"></a>
## Pq27 matches subvalues

A leaf reports its position as both endpoints, its own offsets, no nested matches and a term query. Java constructs that query on getQuery. Rust returns the stored reference and inherits the empty sub-match default.

Checks concern calls after successful next. Each coordinate read is constant per term. The enclosing query is separate from the term query.

**Compared paths** · SpanWeight.java:349–377 ↔ exec/spans.rs:597–611,701–708,719–737 and matches.rs:57–76

**Commits** · `f40842239`, `4f0de322b`

- SpanWeight.java L349 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWeight.java#L349`) · M34057, M34058, M34059, M34060, M34061, M34062

