# Phrase scoring and direct phrase search

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="phrase-phrase_builder"></a>
## Phrase builder

Java defaults to slop zero and no term cap. It appends incrementally or checks explicit nondecreasing nonnegative positions, one field and an optional positive term limit, then builds arrays and validates slop and shape. Rust builders share a field by construction and check explicit ordering as they append.

Linear construction in terms and bytes. Rust slop is unsigned, fields are public and these Rust builders expose no equivalent configurable cap.

**Compared paths** · PhraseQuery.java:82–202 ↔ query.rs:2146–2209

**Commits** · `60030fbfc`, `b1446c567`

- PhraseQuery.java L82 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L82`) · M20925, M20926, M20927, M20928, M20929, M20930, M20931

<a id="phrase-phrase_constructors"></a>
## Phrase constructors

Java string and byte overloads create same-field Term arrays and a consecutive integer array with supplied or zero slop. Rust collects owned byte vectors and represents implicit offsets with an empty positions vector.

One conversion per term. Rust can defer allocating offsets until positions() is requested.

**Compared paths** · PhraseQuery.java:204–266 ↔ query.rs:2160–2183,2211–2220

**Commits** · `60030fbfc`, `b1446c567`

- PhraseQuery.java L204 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L204`) · M20932, M20933, M20934, M20935, M20936, M20937, M20938

<a id="phrase-phrase_accessors"></a>
## Phrase accessors

Java returns stored field, slop, term and position references or values. Rust exposes fields directly while positions() clones a full explicit list or generates sequential offsets. has_implicit_positions compares offsets relative to the first.

Position expansion takes linear time and temporary storage in Rust. Empty Java phrases have a null field.

**Compared paths** · PhraseQuery.java:284–301 ↔ query.rs:2147–2158,2211–2231

**Commits** · `b1446c567`

- PhraseQuery.java L284 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L284`) · M20939, M20940, M20941, M20942

<a id="phrase-phrase_rewrite"></a>
## Phrase rewrite

Java rewrites zero or one term to no match or a term and subtracts the first position when needed. Rust handles degenerate shapes during execution. The positional scorer rebases nonconsecutive offsets and retains a vector only when it differs from the identity sequence.

Rebasing takes linear work. This describes construction in the scorer tree. Direct segment APIs use separate evaluators.

**Compared paths** · PhraseQuery.java:303–318 ↔ exec/build.rs:376–388,522–538, exec/extended.rs:514–533,573–591, exec/phrase.rs:385–394

**Commits** · `b1446c567`, `65887edd6`

- PhraseQuery.java L303 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L303`) · M20943
- phrase.rs L385 (`crates/lucene-search/src/exec/phrase.rs#L385`) · M75084

<a id="phrase-phrase_visitor"></a>
## Phrase visitor

Both check the field and deliver the full sequence to a MUST subvisitor. Rust constructs a temporary vector of field and term byte copies before calling consume_terms.

Linear in supplied terms and byte lengths. Java can reuse its existing array.

**Compared paths** · PhraseQuery.java:320–327 ↔ query_visitor.rs:422–434

**Commits** · `01ac19e45`

- PhraseQuery.java L320 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L320`) · M20944

<a id="phrase-phrase_postings_metadata"></a>
## Phrase postings metadata

Java creates postings metadata from an array or list, sorting multi-term alternatives and comparing or hashing position and terms independently of the cursor. Rust carries a slot and cost with the cursor. For explicit exact phrases it orders by position and term before stable cost ordering.

Sorting C entries is O(C log C). Tied and distinct document costs can result in different alignment orders. Metadata identity is separate from query identity.

**Compared paths** · PhraseQuery.java:342–417,546–548 ↔ exec/phrase.rs:48–69,205–216, exec/extended.rs:573–587

**Commits** · `ac04e49f8`, `94663b11d`

- PhraseQuery.java L342 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L342`) · M20945, M20946, M20948, M20949
- phrase.rs L57 (`crates/lucene-search/src/exec/phrase.rs#L57`) · M75069

<a id="phrase-phrase_stats"></a>
## Phrase stats

Java requires normalized multi-term input, builds term states and uses reader statistics when scoring. An absent leaf state stops the matcher with an assertion-only docFreq check. Rust requires each term locally, using global statistics when supplied and accumulating BM25 IDF in double precision.

One lookup per phrase occurrence, including repeats. Other similarities construct their own scorer and multi-phrase alternatives have a separate path.

**Compared paths** · PhraseQuery.java:461–493,520–529,558–560 ↔ exec/build.rs:540–589,609–629, phrase_search.rs:551–576, multi_segment.rs:847–851

**Commits** · `94663b11d`, `65887edd6`, `2090b1bc4`, `1d63ce32b`

- PhraseQuery.java L461 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L461`) · M20952, M20954

<a id="phrase-phrase_render"></a>
## Phrase render

Both format a field prefix when needed, join same-position terms with a vertical bar, mark gaps with question marks, quote the phrase and append nonzero slop. Both allocate by the largest position, with Rust additionally joining a vector of strings.

Storage follows the positional span and output length. Repeated same-position concatenation copies prior text.

**Compared paths** · PhraseQuery.java:563–608 ↔ query_builder.rs:619–647

**Commits** · `902ef1c09`

- PhraseQuery.java L563 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L563`) · M20955

<a id="phrase-phrase_identity"></a>
## Phrase identity

Java compares and hashes slop, term array and concrete position array. Rust derives Eq and Hash for field, terms, slop and stored positions and borrows the query as a Boolean leaf key.

Linear worst case in terms, bytes and represented offsets. Equality operates on stored data while positions() can generate offsets on demand.

**Compared paths** · PhraseQuery.java:611–630 ↔ query.rs:1050–1086,2146–2175,2188–2220

**Commits** · `b1446c567`, `3f59e1f06`

- PhraseQuery.java L611 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L611`) · M20956, M20957, M20958

<a id="phrase-phrase_cost"></a>
## Phrase cost

The matcher estimates cost per term as 256 plus seven times the mean occurrence count in matching documents. Rust floors the denominator at one and Java asserts positive docFreq. The scorer caches the sum and exposes it in constant time.

Linear setup by phrase width. Estimated confirmation cost is independent of actual positional gaps in a candidate.

**Compared paths** · PhraseQuery.java:431–452,542, PhraseMatcher.java:35–37,85–87, PhraseScorer.java:71–74 ↔ exec/phrase.rs:36–45,606–608, exec/build.rs:568

**Commits** · `94663b11d`

- PhraseQuery.java L446 (`java/core/src/java/org/apache/lucene/search/PhraseQuery.java#L446`) · M20950
- PhraseMatcher.java L35 (`java/core/src/java/org/apache/lucene/search/PhraseMatcher.java#L35`) · M20909, M20920
- PhraseScorer.java L71 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L71`) · M20964
- phrase.rs L42 (`crates/lucene-search/src/exec/phrase.rs#L42`) · M75068, M75099

<a id="phrase-phrase_state"></a>
## Phrase state

Java keeps the conjunction, impact-aware approximation and maximum-score cache through the matcher. Rust stores these concerns alongside cursor and pending state, using impact-aware movement for exact top scores. Other modes advance the ordinary conjunction.

Rust reserves linear per-term metadata and empty position buffers. Sloppy phrases use different bounds.

**Compared paths** · PhraseScorer.java:38–48, PhraseMatcher.java:40–43, ExactPhraseMatcher.java:62–93 ↔ exec/phrase.rs:205–242,379–381

**Commits** · `94663b11d`, `ccb9ae7c5`

- PhraseScorer.java L38 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L38`) · M20961
- PhraseMatcher.java L40 (`java/core/src/java/org/apache/lucene/search/PhraseMatcher.java#L40`) · M20910, M20911
- ExactPhraseMatcher.java L85 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L85`) · M19969, M19970
- phrase.rs L379 (`crates/lucene-search/src/exec/phrase.rs#L379`) · M75083

<a id="phrase-phrase_doc_walk"></a>
## Phrase doc walk

Rust exposes the first cost-ordered postings cursor as current ID and cost. It advances lagging cursors to the candidate, restarting on the first overshoot, and advertises two-phase matching. Java obtains its exact iterator by wrapping the approximation with confirmation.

Per alignment pass up to C cursor checks plus seeks. The approximation alone is insufficient to establish an exact hit.

**Compared paths** · PhraseScorer.java:50–69,78–81,98–101, ExactPhraseMatcher.java:62–76 ↔ exec/phrase.rs:476–493,526–560

**Commits** · `94663b11d`, `ccb9ae7c5`

- PhraseScorer.java L78 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L78`) · M20965, M20967
- phrase.rs L476 (`crates/lucene-search/src/exec/phrase.rs#L476`) · M75089, M75093, M75094, M75095, M75096, M75097

<a id="phrase-phrase_freq_bound"></a>
## Phrase freq bound

Java loads term frequencies once to compute the exact minimum and resets counters without rereading when available. Rust uses cursor frequencies for the bound and initializes relative position and unread counts on demand. The sloppy upper bound uses a frequency sum.

Linear over terms. The exact minimum is the pruning input. Multiplicity and lead order require separate reasoning from the bound calculation.

**Compared paths** · PhraseMatcher.java:53–56, ExactPhraseMatcher.java:95–128, PhraseScorer.java:54–68 ↔ exec/phrase.rs:563–603, phrase_scorer.rs:155–177,293–301

**Commits** · `94663b11d`, `a7119ad47`

- PhraseMatcher.java L53 (`java/core/src/java/org/apache/lucene/search/PhraseMatcher.java#L53`) · M20912, M20913
- ExactPhraseMatcher.java L95 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L95`) · M19971, M19972

<a id="phrase-phrase_leg"></a>
## Phrase leg

Java stores postings and offset with each mutable counter. Rust shares an ExactLeg interface between tree and direct cursors, exposing frequency, position reads and the original slot. Direct cursors translate postings errors and tree cursors can count reads under test.

Constant adapter work per call plus the codec operation. Alignment state lives in separate slot-indexed storage.

**Compared paths** · ExactPhraseMatcher.java:38–46,134–145 ↔ exec/phrase.rs:113–125, phrase_scorer.rs:254–274

**Commits** · `a7119ad47`

- ExactPhraseMatcher.java L43 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L43`) · M19967
- phrase.rs L114 (`crates/lucene-search/src/exec/phrase.rs#L114`) · M75070, M75071, M75072
- phrase_scorer.rs L255 (`crates/lucene-search/src/phrase_scorer.rs#L255`) · M78826, M78827, M78828, M78829, M78830, M78831

<a id="phrase-phrase_exact_walk"></a>
## Phrase exact walk

Java advances toward a lead-relative expected position and returns one unit of weight per exact match. Rust initializes relative coordinates by slot, advances laggards toward the maximum and can checkpoint the first match. Finishing counts that match and advances the lead for further occurrences.

Each general alignment round scans the legs and advances positions monotonically. Pair setup is specialized. This does not assume identical lead choice.

**Compared paths** · PhraseMatcher.java:59–66, ExactPhraseMatcher.java:134–184, PhraseScorer.java:84–96 ↔ phrase_scorer.rs:283–313,323–367, exec/phrase.rs:418–438,610–620

**Commits** · `a7119ad47`, `4bc4af6b8`, `e35aa0fcb`

- ExactPhraseMatcher.java L134 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L134`) · M19973, M19975
- PhraseMatcher.java L59 (`java/core/src/java/org/apache/lucene/search/PhraseMatcher.java#L59`) · M20914, M20915
- phrase_scorer.rs L283 (`crates/lucene-search/src/phrase_scorer.rs#L283`) · M78832, M78833, M78835

<a id="phrase-phrase_exact_pair"></a>
## Phrase exact pair

For two unscored terms Rust compares positions after subtracting offsets, moving the lower relative coordinate until the first equality or exhaustion. The no-score call passes no checkpoint storage. Two singleton occurrences can compare immediately.

At most the sum of both frequencies in position reads and constant loop state. The scored path can preserve a checkpoint.

**Compared paths** · ExactPhraseMatcher.java:134–178 ↔ phrase_scorer.rs:371–431, exec/phrase.rs:422–427

**Commits** · `e35aa0fcb`

- phrase_scorer.rs L371 (`crates/lucene-search/src/phrase_scorer.rs#L371`) · M78836

<a id="phrase-phrase_match_extents"></a>
## Phrase match extents

Java reads first and last aligned positions and their start and end offsets directly from postings. Rust has separate matches machinery that records those four values from indexed occurrences for each alignment.

Java getters are constant time. Rust span output grows with alignments, independently of scoring frequency buffers.

**Compared paths** · PhraseMatcher.java:69–78, ExactPhraseMatcher.java:186–204 ↔ matches.rs:767–821,825–851

**Commits** · `4f0de322b`

- PhraseMatcher.java L69 (`java/core/src/java/org/apache/lucene/search/PhraseMatcher.java#L69`) · M20916, M20917, M20918, M20919
- ExactPhraseMatcher.java L186 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L186`) · M19976, M19977, M19978, M19979

<a id="phrase-phrase_sloppy_buffer"></a>
## Phrase sloppy buffer

Rust reuses vectors of occurrences in query-slot order, building borrowed slices inline through eight slots or on the heap above eight. Tree confirmation records first weight and retains a tail for scoring, while the direct scorer computes total weight with a singleton-pair shortcut.

Buffer capacity can track high per-document frequencies. The tail affects subsequent matching work after occurrence loading.

**Compared paths** · PhraseScorer.java:84–96, SloppyPhraseMatcher.java:154–185 ↔ exec/phrase.rs:440–474,597–620, phrase_scorer.rs:178–204,223–251

**Commits** · `a7119ad47`, `4bc4af6b8`

- phrase.rs L440 (`crates/lucene-search/src/exec/phrase.rs#L440`) · M75088
- phrase_scorer.rs L223 (`crates/lucene-search/src/phrase_scorer.rs#L223`) · M78825

<a id="phrase-phrase_norm_score"></a>
## Phrase norm score

Rust installs a shared similarity scorer with a precomputed global maximum. It scores with a raw norm or default one. The BM25 path instead caches the inverse norm by current document so the bound and score can share the read.

Constant per-scorer norm cache metadata. Custom score costs and upper-bound guarantees depend on the similarity.

**Compared paths** · PhraseScorer.java:55–65,84–96 ↔ exec/phrase.rs:398–413,513–522,622–627

**Commits** · `65887edd6`, `94663b11d`

- phrase.rs L398 (`crates/lucene-search/src/exec/phrase.rs#L398`) · M75085, M75086, M75092

<a id="phrase-phrase_global_bound"></a>
## Phrase global bound

The Rust global bound is the BM25 weight or installed similarity maximum. Impact lists use table-based BM25 scoring or a per-impact similarity fold. The non-impact movement path can exhaust its lead on a strictly higher top-score minimum.

Constant global check, linear work in the impact list for a local bound. Requires a conservative similarity maximum.

**Compared paths** · PhraseScorer.java:54–65, MaxScoreCache.java:74–102 ↔ exec/phrase.rs:245–269,499–511

**Commits** · `ccb9ae7c5`, `f272cb854`

- phrase.rs L245 (`crates/lucene-search/src/exec/phrase.rs#L245`) · M75075, M75076, M75090, M75091

<a id="phrase-phrase_impact_levels"></a>
## Phrase impact levels

Java picks a minimum-cost impacts source as level reference and Rust uses its first cost-sorted term. At a requested end each takes the first covering level per source, skipping uncovered and dummy lists. Rust reuses term buffers and exposes one terminal level for sloppy phrases.

Up to a scan of available levels per term, plus list copying and merge. The reference endpoint is inclusive.

**Compared paths** · ExactPhraseMatcher.java:207–218,244–309 ↔ exec/phrase.rs:205–216,272–287,306–327

**Commits** · `ccb9ae7c5`, `8cd26cfa2`

- ExactPhraseMatcher.java L207 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L207`) · M19980, M19983, M19984, M19985, M19986
- phrase.rs L272 (`crates/lucene-search/src/exec/phrase.rs#L272`) · M75077, M75078, M75080

<a id="phrase-phrase_impact_merge"></a>
## Phrase impact merge

Both select the lowest current frequency and highest unsigned norm seen, combine equal norms, stop on the first exhausted list and return dummy or single-list data for degenerate inputs. Java primes subiterators and orders by frequency in a heap. Rust uses one cursor per list, scanning all heads at each distinct frequency.

Rust keeps eight indices inline and allocates above eight. Cost depends on list width, distinct frequencies before exhaustion and how often heads coincide.

**Compared paths** · ExactPhraseMatcher.java:220–242,284–379 ↔ exec/phrase.rs:130–200

**Commits** · `ccb9ae7c5`, `8cd26cfa2`, `f2aa49404`

- ExactPhraseMatcher.java L227 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L227`) · M19981, M19982, M19987, M19988
- phrase.rs L141 (`crates/lucene-search/src/exec/phrase.rs#L141`) · M75073

<a id="phrase-phrase_shallow_cache"></a>
## Phrase shallow cache

Exact shallow advance forwards the target to every cursor. The lead defines the first boundary. A covering level reuses a cached maximum until its endpoint grows and an uncovered request uses the global bound. Sloppy shallow advance returns the sentinel.

One shallow operation per exact term plus level search. Rust tree cache has four fixed entries, so the comparison assumes supported cursor level counts.

**Compared paths** · ExactPhraseMatcher.java:383–388, PhraseScorer.java:109–117, MaxScoreCache.java:96–133 ↔ exec/phrase.rs:291–302,632–650

**Commits** · `ccb9ae7c5`

- ExactPhraseMatcher.java L383 (`java/core/src/java/org/apache/lucene/search/ExactPhraseMatcher.java#L383`) · M19989
- PhraseScorer.java L109 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L109`) · M20969, M20970
- phrase.rs L291 (`crates/lucene-search/src/exec/phrase.rs#L291`) · M75079, M75101, M75102

<a id="phrase-phrase_impact_target"></a>
## Phrase impact target

A strictly higher minimum invalidates the current competitive endpoint. While the level-zero maximum is too low the search skips past the largest proven losing level, handling no skip and end sentinels separately. Equal maxima are kept.

Work follows skipped boundaries and cache misses. Java asserts a nondecreasing minimum and Rust relies on caller publication order.

**Compared paths** · PhraseScorer.java:103–107, ImpactsDISI.java:56–99, MaxScoreCache.java:137–158 ↔ exec/phrase.rs:334–375,654–660

**Commits** · `ccb9ae7c5`

- PhraseScorer.java L103 (`java/core/src/java/org/apache/lucene/search/PhraseScorer.java#L103`) · M20968
- phrase.rs L334 (`crates/lucene-search/src/exec/phrase.rs#L334`) · M75081, M75082, M75103

<a id="phrase-phrase_direct_skip_policy"></a>
## Phrase direct skip policy

The direct scorer creates ImpactSkip lazily for a positive minimum, storing two level bounds, reusable impact vectors and an optional 256-entry norm table. It samples 16 checks then keeps skipping when skipped times 16 reaches checks. A changed threshold resets the sample.

The ratio is a local heuristic. The Java impact iterator does not use this sample gate. A skipped opportunity still leaves candidate-level checks.

**Compared paths** · ImpactsDISI.java:56–99 ↔ phrase_scorer.rs:100–145,438–512

**Commits** · `f2aa49404`

- phrase_scorer.rs L438 (`crates/lucene-search/src/phrase_scorer.rs#L438`) · M78838, M78839, M78840

<a id="phrase-phrase_direct_levels"></a>
## Phrase direct levels

For direct positions cursors Rust distinguishes one or two levels from frequency support and the level-one sentinel. It loads the first level covering the lead boundary, skips dummy or empty buffers, merges the remainder and caches the maximum by endpoint.

The no-frequency case supplies a unit impact. At most two levels per term here, plus costs of list copies and merging.

**Compared paths** · ExactPhraseMatcher.java:259–329, MaxScoreCache.java:124–133 ↔ phrase_scorer.rs:514–575

**Commits** · `f2aa49404`

- phrase_scorer.rs L514 (`crates/lucene-search/src/phrase_scorer.rs#L514`) · M78841, M78842, M78843, M78844

<a id="phrase-phrase_direct_target"></a>
## Phrase direct target

Rust shallow-advances all direct cursor doc streams, keeps targets already covered and skips losing intervals up to a qualifying boundary or exhaustion. It increments the check count on entry to a fresh block and skipped count on each losing iteration.

Per-boundary cost grows with terms and impact cache misses. Multiple skipped blocks can accrue in one check.

**Compared paths** · ExactPhraseMatcher.java:383–388, ImpactsDISI.java:67–99 ↔ phrase_scorer.rs:577–636

**Commits** · `f2aa49404`

- phrase_scorer.rs L577 (`crates/lucene-search/src/phrase_scorer.rs#L577`) · M78845, M78846

<a id="phrase-phrase_direct_threshold"></a>
## Phrase direct threshold

Instead of dividing for every bound check the Rust direct BM25 path binary-searches ordered nonnegative f32 bit patterns for the smallest x with weight minus weight divided by (1+x) reaching the threshold. It compares maximum frequency times inverse norm to that value.

About 31 bisection probes per changed threshold, constant comparison per candidate. The monotone search assumes ordinary finite nonnegative BM25 inputs.

**Compared paths** · PhraseScorer.java:54–65 ↔ phrase_scorer.rs:137–174,649–668

**Commits** · `44cae8a76`

- phrase_scorer.rs L649 (`crates/lucene-search/src/phrase_scorer.rs#L649`) · M78847

<a id="phrase-phrase_impact_fixture"></a>
## Phrase impact fixture

A fixture constructs frequency and norm pairs, checks the merged sequence with two lists and nine alternating lists and checks dummy and one-list branches.

Source assertions only. Both inline and spill indexing are exercised by the fixture design, with a small set of distinct frequencies.

**Compared paths** · ExactPhraseMatcher.java:284–379 ↔ exec/phrase.rs:667–690

**Commits** · `8cd26cfa2`

- phrase.rs L667 (`crates/lucene-search/src/exec/phrase.rs#L667`) · M75104, M75105

<a id="phrase-phrase_lazy_fixture"></a>
## Phrase lazy fixture

A five-document paired-term fixture checks two position reads during confirmation and no generic walks. Its scored modes expect 8190 additional reads on the last document and none on repeat scoring. The no-score mode advances directly to exhaustion.

Source assertions only. The fixture uses aligned repeats and no competitive cutoff.

**Compared paths** · PhraseScorer.java:54–96 ↔ exec/phrase.rs:695–741, phrase_scorer.rs:315–321

**Commits** · `4bc4af6b8`, `e35aa0fcb`

- phrase_scorer.rs L319 (`crates/lucene-search/src/phrase_scorer.rs#L319`) · M78834
- phrase.rs L695 (`crates/lucene-search/src/exec/phrase.rs#L695`) · M75106

<a id="phrase-phrase_exact_slices"></a>
## Phrase exact slices

Rust dispatches two slices to a pair loop. For general consecutive slots it enumerates first-slot positions, advances follower cursors monotonically to the target offset and stops when a follower exhausts. Existence mode stops at first success and counting mode continues.

At most one forward traversal per follower plus candidate comparisons across slots. Up to 32 follower indices fit inline and wider inputs use a vector.

**Compared paths** · ExactPhraseMatcher.java:134–184 ↔ phrase_search.rs:25–102,180–182

**Commits** · `60030fbfc`, `3d1a25bae`

- phrase_search.rs L25 (`crates/lucene-search/src/phrase_search.rs#L25`) · M78848, M78849, M78850, M78853

<a id="phrase-phrase_pair_slices"></a>
## Phrase pair slices

For two sorted slices both Rust loops compare the second position with the first plus one. The existence loop stops on equality. The count loop advances the second only if behind, otherwise the first, using boolean increments.

Linear in both slices and constant auxiliary space. This is the consecutive-position slice implementation.

**Compared paths** · ExactPhraseMatcher.java:134–178 ↔ phrase_search.rs:109–152

**Commits** · `42a3beda6`, `3d1a25bae`

- phrase_search.rs L109 (`crates/lucene-search/src/phrase_search.rs#L109`) · M78851, M78852

<a id="phrase-phrase_flat_positions"></a>
## Phrase flat positions

A Rust helper reads a flat positions stream and doc starts, omits deleted IDs from the returned index and preserves original start and end spans into the positions buffer. An absent field or term yields no result.

Storage follows all decoded positions plus document IDs and spans. This helper materializes positional data separately from the cursor-based matcher.

**Compared paths** · PhraseQuery.java:517–542, ExactPhraseMatcher.java:111–145 ↔ phrase_search.rs:205–238

**Commits** · `3d1a25bae`

- phrase_search.rs L207 (`crates/lucene-search/src/phrase_search.rs#L207`) · M78854

<a id="phrase-phrase_positions_guard"></a>
## Phrase positions guard

Both Rust entry checks obtain field index options and exempt fewer than two slots. An existing field without positions raises an illegal-state error, formatting the query lazily. A missing field passes this check for normal absence handling.

The check normally takes a field lookup and constant predicate work. Query formatting costs are paid only on error.

**Compared paths** · PhraseQuery.java:303–315,502–515, MultiPhraseQuery.java:181–192,250–268 ↔ phrase_search.rs:246–305

**Commits** · `3d1a25bae`

- phrase_search.rs L246 (`crates/lucene-search/src/phrase_search.rs#L246`) · M78855, M78856, M78857, M78858, M78859, M78860

<a id="phrase-phrase_direct_unscored"></a>
## Phrase direct unscored

The direct Rust collector returns early for empty or absent terms and delegates one term. Otherwise it intersects doc vectors, masks deletions, maps candidates to posting ordinals using a snapshot, decodes selected positions and checks adjacent or sloppy alignment before collecting in order.

Retained data includes term docs, frequencies, a doc snapshot and candidate position buffers. This direct matcher and the positional scorer tree have separate dispatch.

**Compared paths** · PhraseQuery.java:303–315,520–552, ExactPhraseMatcher.java:62–82 ↔ phrase_search.rs:350–465

**Commits** · `60030fbfc`, `e33494493`, `3d1a25bae`

- phrase_search.rs L350 (`crates/lucene-search/src/phrase_search.rs#L350`) · M78861

<a id="phrase-phrase_direct_score"></a>
## Phrase direct score

The public wrapper supplies local statistics. The stats-taking path can score lazy cursors when every docFreq exceeds one and doc input is available. The fallback forms posting snapshots before live intersection, retains original ordinals for decoding and returns nonzero adjacent or sloppy frequencies for BM25 scoring.

Fallback storage follows postings, candidate positions and the output vector. Its dispatch depends on the least frequent term and available streams.

**Compared paths** · PhraseQuery.java:461–493,520–552, PhraseScorer.java:84–96 ↔ phrase_search.rs:493–506,551–631,639–752

**Commits** · `f9002cd3f`, `e33494493`, `3d1a25bae`, `1d63ce32b`

- phrase_search.rs L493 (`crates/lucene-search/src/phrase_search.rs#L493`) · M78862, M78864

<a id="phrase-phrase_multi_slot_docs"></a>
## Phrase multi slot docs

Java builds one iterator per slot from its present alternatives. Rust direct slot resolution visits each alternative's IDs, sets membership bits and returns a sorted deduplicated vector.

Work includes postings traversal and conversion of the union to IDs. Slot position multiplicity is handled separately.

**Compared paths** · MultiPhraseQuery.java:270–302,409–456 ↔ phrase_search.rs:763–778

**Commits** · `eb76a889c`, `3d1a25bae`

- phrase_search.rs L763 (`crates/lucene-search/src/phrase_search.rs#L763`) · M78865

<a id="phrase-phrase_multi_slot_positions"></a>
## Phrase multi slot positions

Rust intersects every present alternative with the candidate IDs by a monotone cursor, decodes wanted posting ordinals, appends positions per candidate, sorts without deduplication and flattens with start offsets. Java merges position lists for the current document.

Rust scans candidates per alternative and sorts each merged list. Workspace includes per-candidate vectors and a flat output with u32 offsets.

**Compared paths** · MultiPhraseQuery.java:270–302,409–460,527–575 ↔ phrase_search.rs:784–855

**Commits** · `eb76a889c`, `3d1a25bae`

- phrase_search.rs L784 (`crates/lucene-search/src/phrase_search.rs#L784`) · M78866

<a id="phrase-phrase_multi_ids"></a>
## Phrase multi ids

The public Rust ID-only API calls the shared multi-phrase evaluator with an adapter that pushes doc IDs and ignores each score, then replays the collected IDs to the caller.

An additional vector scales with hits. This is the direct segment adapter, separate from ordinary Boolean no-score execution.

**Compared paths** · MultiPhraseQuery.java:181–192,242–311 ↔ phrase_search.rs:860–897

**Commits** · `eb76a889c`, `3d1a25bae`

- phrase_search.rs L860 (`crates/lucene-search/src/phrase_search.rs#L860`) · M78867, M78868, M78869

<a id="phrase-phrase_multi_score"></a>
## Phrase multi score

Both Rust scored wrappers forward to one evaluator. It checks local term presence before consulting any supplied global statistics, accumulates IDFs in double precision and applies BM25 to multi-slot frequencies. A single slot instead sums individual term scores in a map and sorts by doc ID.

Java constructs reader term statistics before leaf postings. Single-slot Rust output sorting costs O(H log H) for H distinct hits. Scorer-tree statistics use a separate implementation.

**Compared paths** · MultiPhraseQuery.java:181–192,211–238,270–302 ↔ phrase_search.rs:903–1030

**Commits** · `eb76a889c`, `3d1a25bae`

- phrase_search.rs L903 (`crates/lucene-search/src/phrase_search.rs#L903`) · M78870, M78871, M78872

<a id="phrase-phrase_multi_freq"></a>
## Phrase multi freq

Rust collects each slot union, intersects and masks IDs, loads per-slot position arrays, then calls the frequency callback for each positive alignment. The single-document helper filters callbacks by the requested ID. Java can drive aligned slot iterators.

The callback helper walks the candidate set even for a single target. Scratch depends on slot unions and all selected positions. This direct evaluator uses slot order.

**Compared paths** · MultiPhraseQuery.java:242–311, ExactPhraseMatcher.java:62–82,134–178 ↔ phrase_search.rs:1036–1148

**Commits** · `eb76a889c`, `3d1a25bae`

- phrase_search.rs L1036 (`crates/lucene-search/src/phrase_search.rs#L1036`) · M78873, M78874

