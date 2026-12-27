# Function scoring and term weights

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="function-function_context"></a>
## Function context

Java creates the value-source context on the searcher, opens leaf values and uses reader maxDoc. Rust resolves the prepared source through GlobalStats, shares the context by Arc and takes maxDoc from the leaf or reader. Missing preparation yields IllegalState and a missing bound yields MissingSegmentReader.

Per-leaf setup depends on the source. Constant wrapper storage excludes shared context and value readers.

**Compared paths** · FunctionQuery.java:67–79,110–117, exec/function.rs:29–75,171–184, function/mod.rs:1575–1586

**Commits** · `951494268`, `fc18e364b`

- function.rs L29 (`crates/lucene-search/src/exec/function.rs#L29`) · M74723, M74724, M74726, M74736

<a id="function-function_all_docs"></a>
## Function all docs

Both walk every document below maxDoc, look up its float value, substitute zero for negative or NaN values and otherwise multiply by the boost. Rust uses a saturating next target and exposes cost maxDoc. Both give an infinite score ceiling.

Scalar movement is constant. Full enumeration visits maxDoc candidates prior to external live-document filtering.

**Compared paths** · FunctionQuery.java:110–142, exec/function.rs:121–145

**Commits** · `951494268`

- function.rs L121 (`crates/lucene-search/src/exec/function.rs#L121`) · M74728, M74729, M74730, M74731, M74732, M74733

<a id="function-function_live_batches"></a>
## Function live batches

Rust chooses aligned runs ending at the next multiple of 64 or range end, skips fully deleted runs, fills scores in bulk, clamps and boosts, then advances to the next run. Java inherited batching collects up to 64 live documents through scalar score calls.

Rust retains at most 64 live IDs in one aligned run. Traversing deleted runs can require many more membership probes.

**Compared paths** · FunctionQuery.java:129–142, Scorer.java:118–132, exec/function.rs:95–118,148–167

**Commits** · `fdcbd8d08`

- function.rs L95 (`crates/lucene-search/src/exec/function.rs#L95`) · M74727, M74734, M74735

<a id="function-function_range_setup"></a>
## Function range setup

Both open values using a reader-prepared context and pass optional endpoints and inclusion flags to the range scorer. The outer boost is unused. Rust passes maxDoc explicitly and boxes the resulting scorer.

Endpoint parsing, precision and cost depend on the value-source implementation.

**Compared paths** · FunctionRangeQuery.java:137–150,168–174, exec/function.rs:291–312

**Commits** · `951494268`, `fc18e364b`

- function.rs L291 (`crates/lucene-search/src/exec/function.rs#L291`) · M74750, M74751

<a id="function-function_range_cursor"></a>
## Function range cursor

Both use all documents as approximation and ask the values to confirm a range. The range match cost is five plus the value cost. Score reads the current float, replacing NaN or negative infinity with negative Float.MAX_VALUE. The upper bound is infinite.

Finite negative values remain possible under these source semantics. A stand-alone full pass visits the leaf, while conjunctions can advance to selected candidates.

**Compared paths** · ValueSourceScorer.java:39–61,69–109, exec/function.rs:191–224, function/queries.rs:181–210

**Commits** · `951494268`

- function.rs L191 (`crates/lucene-search/src/exec/function.rs#L191`) · M74737, M74738, M74739, M74740, M74741, M74742, M74743, M74744, M74745

<a id="function-function_range_batch"></a>
## Function range batch

Rust accumulates aligned live runs until at least 64 matches or the bound, applies the scalar score floor, and confirms the next position. For membership only it requests ordered accepted IDs without scores and walks input and matches together to fill keep flags. Candidate storage is reused.

A final run can bring a scored batch to 127 entries. Sparse matches can force scans well beyond 64 candidates. Membership relies on ascending IDs.

**Compared paths** · ValueSourceScorer.java:45–61,84–97, Scorer.java:118–132, exec/function.rs:229–286

**Commits** · `fdcbd8d08`

- function.rs L229 (`crates/lucene-search/src/exec/function.rs#L229`) · M74746, M74747, M74748, M74749

<a id="function-function_predicate"></a>
## Function predicate

Java and Rust open a rewritten source without scores, use all docs as an approximation and short-circuit the predicate on absent values. Both use configured match cost and a constant-score wrapper carrying the boost. The Rust inner iterator reports zero for its own score and bound.

Scalar work includes one source seek per tested ID and a predicate only for present values. Constant scoring does not provide an index for the predicate.

**Compared paths** · FunctionMatchQuery.java:85–114, exec/function.rs:332–355,386–425

**Commits** · `951494268`, `fc18e364b`

- function.rs L333 (`crates/lucene-search/src/exec/function.rs#L333`) · M74752, M74753, M74754, M74755, M74756, M74757, M74760, M74761, M74762, M74763, M74764

<a id="function-function_predicate_batch"></a>
## Function predicate batch

Rust fills doubles and existence flags with a zero score input when the source supports batches and tests only present values. Otherwise it loops over exact seeks. Either route advances the approximation to the last input when nonempty.

Scratch doubles and score slots scale with batch length. The caller supplies equally sized output flags.

**Compared paths** · FunctionMatchQuery.java:92–105, exec/function.rs:361–385, values_source.rs:60–91

**Commits** · `fdcbd8d08`

- function.rs L361 (`crates/lucene-search/src/exec/function.rs#L361`) · M74759

<a id="function-function_score_api"></a>
## Function score api

Both retain wrapped query and source and provide direct accessors. The value factory wraps a multiplicative source, and the query factory additionally wraps a query source and scalar boost. Rust boxes the clause and shares sources with Arc. Formatting traverses the wrapped query and source description.

The Rust constructor defaults the optional minimum score to absent. Formatting costs track description length.

**Compared paths** · FunctionScoreQuery.java:55–106,138–141, function/queries.rs:274–347

**Commits** · `951494268`, `3fc5f8940`

- FunctionScoreQuery.java L55 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L55`) · M32091, M32092, M32093, M32094, M32095, M32099

<a id="function-function_score_identity"></a>
## Function score identity

Java equality and hashing descend through wrapped query, multiplicative boost and query boost factors. Rust compares the inner clause, source equality key and optional minimum score bits. Structural hashing includes the same inputs. Source names for the wrappers are composed recursively.

A source can override its equality key. Verify the key semantics of each decoder and custom source separately. Building string keys costs proportional to the representation.

**Compared paths** · FunctionScoreQuery.java:143–154,307–313,332–340,386–402, function/queries.rs:337–354,475–488,582–596, values_source.rs:301–308, query/partial.rs:220–226

**Commits** · `951494268`, `9622ab516`, `3fc5f8940`

- FunctionScoreQuery.java L143 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L143`) · M32100, M32101, M32116, M32118, M32119, M32127, M32128, M32129

<a id="function-function_score_walk"></a>
## Function score walk

Java rewrites the inner query and preserves the source, returning the original wrapper when unchanged. It visits the child as MUST. Rust generic structural rewrite passes ordinary extended leaves through. Preparation can separately traverse exposed children and source queries. Visitor dispatch distinguishes VisitOnly and recorded visits from the extended fallback.

Preparation, structural rewrite and public visitor traversal are separate routes. Traversal costs follow the children exposed by the selected route.

**Compared paths** · FunctionScoreQuery.java:124–136, query.rs:785–876, query_visitor.rs:508–585, extended_query.rs:281, function/mod.rs:1450–1469

**Commits** · `951494268`, `fc18e364b`

- FunctionScoreQuery.java L124 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L124`) · M32097, M32098

<a id="function-function_weight"></a>
## Function weight

Java chooses complete scoring only when scores and source both require it. Rust bypasses the wrapper in no-score mode without a minimum. Otherwise it resolves the prepared source, builds the inner scorer in source-selected mode and opens values with a shared score cell. Both propagate absence of the inner scorer.

Rust also supports a source that applies boost to the wrapped query and an optional score threshold. Opening value readers and child scorers dominates fixed wrapper state.

**Compared paths** · FunctionScoreQuery.java:108–122,162–167,233–260, exec/function.rs:567–637

**Commits** · `951494268`, `fc18e364b`, `5a5347c47`, `3fc5f8940`

- FunctionScoreQuery.java L108 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L108`) · M32096, M32102, M32105
- function.rs L567 (`crates/lucene-search/src/exec/function.rs#L567`) · M74781, M74782, M74783

<a id="function-function_weight_delegation"></a>
## Function weight delegation

Java delegates matches and count to the wrapped weight and requires both source and inner cacheability. Rust checks the same two cache conditions. Ordinary no-score execution builds the inner scorer. The default matches route advances a scorer and returns a presence marker.

A delegated weight may expose additional positional detail or count shortcuts. Minimum-score filtering changes eligibility for a no-score bypass.

**Compared paths** · FunctionScoreQuery.java:169–172,262–270, segment_cacheable.rs:70–78, matches.rs:590–630,652–664,1101–1129, exec/function.rs:607–609

**Commits** · `951494268`, `4f0de322b`, `3fc5f8940`

- FunctionScoreQuery.java L169 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L169`) · M32103, M32108, M32109

<a id="function-function_score_input"></a>
## Function score input

Java supplies a DoubleValues view of the scorer. Rust shares a score cell whose exact seek always succeeds and converts stored floats to doubles. Bulk input copies supplied scores, marks all slots present and remembers the last value on a nonempty batch.

Constant scalar state and linear batch copying. Correct use requires the caller to refresh the score before reading a scalar.

**Compared paths** · FunctionScoreQuery.java:233–245, exec/function.rs:431–463,581–596

**Commits** · `951494268`, `fdcbd8d08`

- function.rs L436 (`crates/lucene-search/src/exec/function.rs#L436`) · M74765, M74766, M74767, M74768

<a id="function-function_score_cursor"></a>
## Function score cursor

Java delegates iteration through FilterScorer. Rust directly forwards current document, next, advance, cost, two-phase presence, confirmation and match cost to the wrapped scorer. The wrapper adds a constant amount of dispatch per call.

An approximation candidate may still need confirmation. These methods do not evaluate the replacement score.

**Compared paths** · FunctionScoreQuery.java:233–259, FilterScorer.java:29–71, exec/function.rs:494–515

**Commits** · `951494268`

- function.rs L495 (`crates/lucene-search/src/exec/function.rs#L495`) · M74770, M74771, M74772, M74773, M74774, M74775, M74776

<a id="function-function_score_scalar"></a>
## Function score scalar

Both seek the source at the current document, substitute zero for absent, negative or NaN factors, and convert the double-precision product with boost to a float. Rust refreshes the score cell first for a score-dependent source. Both return infinity as the maximum.

Costs include inner scoring only when required by the selected source contract. Infinite bounds do not rule out candidates by score.

**Compared paths** · FunctionScoreQuery.java:242–257, exec/function.rs:481–492,516–529

**Commits** · `951494268`

- function.rs L485 (`crates/lucene-search/src/exec/function.rs#L485`) · M74769, M74777, M74778
- FunctionScoreQuery.java L242 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L242`) · M32106, M32107

<a id="function-function_score_batches"></a>
## Function score batches

Rust falls back to scalar enumeration when batching is disabled. Otherwise it asks for a scored or unscored child batch, resizes reusable value and presence buffers, fills them and replaces each output score with the combined value. Java inherits the default scorer loop.

Scratch scales with child batch size. Live-document filtering depends on the mask supplied by the caller.

**Compared paths** · FunctionScoreQuery.java:233–259, Scorer.java:118–132, exec/function.rs:532–562,620–635

**Commits** · `fdcbd8d08`, `fa28d6987`

- function.rs L532 (`crates/lucene-search/src/exec/function.rs#L532`) · M74779, M74780

<a id="function-function_multiply"></a>
## Function multiply

Both require scores and multiply the score by a boost value defaulting to one. They rewrite the boost source, delegate cacheability and preserve the original score explanation when no boost matches. Rust combines batches when both sources support it and stores per-batch score values and flags.

The boost values are opened separately from the score input. Source compatibility is independent of the product formula.

**Compared paths** · FunctionScoreQuery.java:277–305,315–330,342–345, function/queries.rs:357–398,401–512

**Commits** · `951494268`, `fdcbd8d08`

- FunctionScoreQuery.java L277 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L277`) · M32110, M32111, M32112, M32113, M32114, M32115, M32117, M32120

<a id="function-function_query_boost"></a>
## Function query boost

Both open the boosting query without the current scorer, return the scalar factor where it has a value and default to one. They delegate rewrite and cacheability and retain a missing inner explanation. Rust tests membership in order for a batch, ignoring the boosting query score.

Work depends on the boosting query iterator and input IDs. The source itself requires no outer score, while its enclosing multiplier does.

**Compared paths** · FunctionScoreQuery.java:353–384,404–417, function/queries.rs:514–616

**Commits** · `951494268`, `fdcbd8d08`

- FunctionScoreQuery.java L353 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L353`) · M32121, M32122, M32123, M32124, M32125, M32126, M32130, M32131

<a id="function-function_minimum"></a>
## Function minimum

Rust extends Lucene function scoring with an optional minimum. The wrapper delegates motion and maximum bounds, exposes two-phase confirmation, checks the inner match before scoring and saves the score for reuse. Comparison is inclusive and rejects NaN. Match cost is fixed at 1000.

This threshold is an OpenSearch extension. Candidate confirmation can require a full score even for a caller collecting only matches.

**Compared paths** · FunctionScoreQuery.java:108–122,233–259, function/queries.rs:277–296, exec/function.rs:633–698

**Commits** · `3fc5f8940`, `fa28d6987`

- function.rs L654 (`crates/lucene-search/src/exec/function.rs#L654`) · M74784, M74785, M74786, M74787, M74788, M74789, M74790, M74791, M74792, M74793

<a id="function-function_minimum_batch"></a>
## Function minimum batch

Rust enables filtered batches only for a batch-preferring one-phase inner scorer. It retries rejected batches until a survivor or exhaustion, then resumes on the next confirmed match. Test source defines specific float and string values and checks deletion masks, gaps, NaN, equality and both scalar and batch cursor state.

The scratch buffer tracks the largest inner batch. Sparse survivors can require repeated reads and lookahead. Fixtures were read only.

**Compared paths** · Scorer.java:82–132, exec/function.rs:654–662,700–737,1003–1070

**Commits** · `fa28d6987`, `a16e2084a`

- function.rs L700 (`crates/lucene-search/src/exec/function.rs#L700`) · M74794, M74795, M74801, M74802, M74803, M74804

<a id="function-function_explain_route"></a>
## Function explain route

Rust reconstructs leaf context for four function families, obtains a child explanation with reader statistics and multiplies nested boost factors on the specialized path. The helper distinguishes negative truncation from NaN substitution. Non-function wrappers return None for other handlers.

Traversal follows boost depth. Explanation allocates detail objects and is separate from the scorer hot path.

**Compared paths** · FunctionQuery.java:144–163, FunctionScoreQuery.java:174–231, exec/function.rs:745–869

**Commits** · `951494268`, `5a5347c47`

- function.rs L745 (`crates/lucene-search/src/exec/function.rs#L745`) · M74796, M74797, M74798, M74799

<a id="function-function_explain_values"></a>
## Function explain values

Rust explains direct functions as a product, range tests via a range scorer, predicates as constant score and score replacement via an inner explanation and freshly opened values. Java score replacement also returns the inner nonmatch early and distinguishes missing, invalid, boosted and ordinary values.

A new scorer is opened during score replacement. The value branch for nonunit boosts and the explanation-value branch for unit boosts have different inputs. Check two-phase and optional minimum behavior separately.

**Compared paths** · FunctionScoreQuery.java:174–231, FunctionRangeQuery.java:152–166, FunctionMatchQuery.java:85–109, FunctionQuery.java:144–163, exec/function.rs:871–995

**Commits** · `951494268`, `5a5347c47`, `3fc5f8940`

- function.rs L871 (`crates/lucene-search/src/exec/function.rs#L871`) · M74800
- FunctionScoreQuery.java L174 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionScoreQuery.java#L174`) · M32104

<a id="function-term_query_state"></a>
## Term query state

Java retains an exact term and optional reader-specific TermStates, revalidating the reader for weight creation. Its query equality and hash use the term only. Rust owns field and bytes and can store an optional document frequency, with complete per-reader states held in GlobalStats. Derived equality includes the optional frequency.

The optional frequency and the separate saved leaf positions model different information. Hashing and comparison scale with field and term length.

**Compared paths** · TermQuery.java:277–310,336–349, query.rs:12–39, global_stats.rs:136–192

**Commits** · `a37e4abc2`, `b69f358b5`

- TermQuery.java L277 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L277`) · M21627, M21628, M21629, M21633, M21634, M21635

<a id="function-term_query_visit"></a>
## Term query visit

Both consult the accepted field before passing the exact term. Rust clones field and bytes into the visitor term. Java query text omits a repeated default field and the weight wraps the query display. Rust clause descriptions use a field prefix.

Visitor and display work scale with term length. Diagnostic rendering and raw term identity have separate contracts.

**Compared paths** · TermQuery.java:114–117,312–329, query_visitor.rs:411–421, explain.rs:378–400

**Commits** · `01ac19e45`, `af844b272`

- TermQuery.java L114 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L114`) · M21615, M21631, M21632

<a id="function-term_query_lookup"></a>
## Term query lookup

Java obtains saved state, seeks an enum once on the supplier and reports document frequency or zero for a missing entry. A separate lookup asserts reader membership and verifies an absent term in debug. Rust reuses a saved positive or negative state or seeks the dictionary, taking cost from leaf statistics.

Saved-state lookup depends on leaf indexing and term length. Reader-state provenance and Java assertions are distinct from a fresh dictionary seek.

**Compared paths** · TermQuery.java:135–145,179–187,205–227, exec/build.rs:811–849, global_stats.rs:182–222

**Commits** · `a3e670e82`, `ac04e49f8`

- TermQuery.java L135 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L135`) · M21617, M21620, M21623, M21624

<a id="function-term_query_bulk"></a>
## Term query bulk

Java unscored weights use a zero scorer and constant iterator supplier. Scored bulk collection uses a batch scorer and a top-level flag controls competitive skipping. Rust builds a docs-only filter or constant leg, reads impacts for TopScores and can collect term batches up to a changing threshold.

The term shape and scorer mode determine which postings are decoded. Full traversal scales with postings visited. Materialized and alternate codec fallbacks are separate.

**Compared paths** · TermQuery.java:80–94,147–177,189–192, exec/build.rs:837–889, exec/bulk.rs:300,1648, bulk_scorer.rs:1324–1361

**Commits** · `a3e670e82`, `e8cd4b8fa`, `2181828bc`

- TermQuery.java L88 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L88`) · M21613, M21619, M21621

<a id="function-term_query_matches"></a>
## Term query matches

Java advances an offsets posting to the requested document and exposes a field-specific matches iterator. Rust asks for occurrences at that document, shares them in an Arc slice and supplies list iterators. An absent term or target yields no match.

Position storage follows target frequency. The fallback for fields without positions synthesizes unknown coordinates.

**Compared paths** · TermQuery.java:97–112, matches.rs:666–742,1083

**Commits** · `4f0de322b`, `17879c70d`

- TermQuery.java L97 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L97`) · M21614

<a id="function-term_query_count"></a>
## Term query count

Java term weights are segment cacheable. Both count using docFreq when no deletions exist, return zero for a missing term or field and fall back to counting live hits when deletions exist. Rust represents unknown with None and propagates dictionary errors.

A cacheability decision is separate from policy admission. Exact counting with a live mask can require postings traversal.

**Compared paths** · TermQuery.java:196–199,259–273, weight_count.rs:66–91, segment_cacheable.rs:38–54,110

**Commits** · `074781688`, `536939dfa`

- TermQuery.java L196 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L196`) · M21622, M21626

<a id="function-term_query_explain"></a>
## Term query explain

Java positions the scorer on the target, reads term frequency and norm, and wraps the similarity explanation or reports no match. Rust obtains live document-frequency pairs, finds the target and handles dummy, configured-similarity and BM25 explanations. Pair construction follows leaf term frequency in documents.

This compares explanation routes only. In a no-score explanation Rust uses frequency one and score zero. The scoring collector has separate paths.

**Compared paths** · TermQuery.java:229–257, explain.rs:924–1001, lib.rs:1409–1428

**Commits** · `af844b272`, `536939dfa`

- TermQuery.java L229 (`java/core/src/java/org/apache/lucene/search/TermQuery.java#L229`) · M21625

