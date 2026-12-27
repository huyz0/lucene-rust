# Multi-term unions, substring and SimpleText

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="stream-dense_shortcut"></a>
## Dense shortcut

If a term occurs in every document bearing the field, all other terms in that field are redundant for membership. Rust replaces the collected vector with that term and resets the frequency sum. Java can return one constant term weight while enumerating.

Linear scan of already collected terms. The comparison is against field document count. This condition does not imply that every segment document matches.

**Compared paths** · MultiTermQueryConstantScoreBlendedWrapper.java:86–100 ↔ exec/multi_term.rs:40–55

**Commits** · `1d63ce32b`, `956084f52`

- multi_term.rs L40 (`crates/lucene-search/src/exec/multi_term.rs#L40`) · M75039

<a id="stream-stream_admission"></a>
## Stream admission

Rust keeps a short head, enables streaming with a field, document input and segment size, and stops on a dense witness. The blended heap holds up to 16 high-frequency terms. Terms at or below 512 postings and overflow go to the union, matching the Java thresholds.

The head is bounded on the streaming route. Without these inputs a caller may need to retain terms or choose another plan.

**Compared paths** · AbstractMultiTermQueryConstantScoreWrapper.java:43, MultiTermQueryConstantScoreBlendedWrapper.java:39–111 ↔ exec/multi_term.rs:195–228,310–327

**Commits** · `956084f52`

- multi_term.rs L195 (`crates/lucene-search/src/exec/multi_term.rs#L195`) · M75042, M75043, M75044, M75047

<a id="stream-union_finalization"></a>
## Union finalization

Rust converts retained winners to lazy document-only legs and combines them with the residual sparse or dense set. The small direct route can cache a rewritten Boolean for two through sixteen terms. One term bypasses general union setup. A constant scorer supplies the outer score.

Cache reuse depends on policy and capacity. Missing document input is guarded higher in the ordinary dispatch. Dense, empty and single-term paths differ.

**Compared paths** · MultiTermQueryConstantScoreBlendedWrapper.java:110–132 ↔ exec/multi_term.rs:262–303,335–397,565–581

**Commits** · `956084f52`, `2a4b81b4a`

- multi_term.rs L262 (`crates/lucene-search/src/exec/multi_term.rs#L262`) · M75046, M75048, M75054

<a id="stream-sparse_growth"></a>
## Sparse growth

Both compare allocated capacity plus the incoming estimate with maxDoc divided by 128. Rust models the Java buffer growth rules and seven-eighths cutoff while storing sparse IDs in one vector. Promotion seeds pooled or fresh words with existing IDs, then ORs postings directly. Sparse completion sorts and deduplicates.

The allocation counter emulates Java admission, not the physical Rust vector capacity. Dense completion distinguishes cardinality from the cost estimate based on average values per document.

**Compared paths** · DocIdSetBuilder.java:187–294 ↔ exec/multi_term.rs:434–562

**Commits** · `8b8cc1717`, `cc90801a9`, `956084f52`

- multi_term.rs L434 (`crates/lucene-search/src/exec/multi_term.rs#L434`) · M75049, M75050, M75051, M75052, M75053

<a id="stream-cursor_union"></a>
## Cursor union

Rust sums costs with saturation and holds an optional residual set alongside concrete legs. Next advances all heads tied at the current document. Target advance moves lagging heads and takes the new minimum. The inner score and bound are zero. Java uses a disjunction approximation with lead cost.

The scan costs linear work per step in the retained head count. Streaming limits that count to sixteen plus one residual set. A standalone constructor can receive other widths.

**Compared paths** · MultiTermQueryConstantScoreBlendedWrapper.java:112–132, DisjunctionDISIApproximation ↔ exec/multi_term.rs:597–664

**Commits** · `2a4b81b4a`, `956084f52`

- multi_term.rs L597 (`crates/lucene-search/src/exec/multi_term.rs#L597`) · M75055, M75056, M75057, M75058, M75059, M75060, M75061, M75062

<a id="stream-bulk_union_materialization"></a>
## Bulk union materialization

One Rust path allocates rounded segment words, directly sets singleton bits and reuses a postings cursor for longer lists. The sparse path appends IDs, sorts and deduplicates before checking live bits and collecting constant one.

Dense storage tracks segment size. Sparse peak tracks postings before deduplication. The caller selects a shape based on cost and available context.

**Compared paths** · DocIdSetBuilder.add and MultiTermQueryConstantScoreBlendedWrapper ↔ exec/multi_term.rs:669–739

**Commits** · `0ed2584b6`, `1d63ce32b`

- multi_term.rs L669 (`crates/lucene-search/src/exec/multi_term.rs#L669`) · M75063, M75064

<a id="stream-windowed_union"></a>
## Windowed union

Exhaustive collection or a small frequency bound can justify filling the full set and popcounting it. Otherwise Rust partitions by document frequency, defers up to sixteen nonsingleton cursors and brings them into 4096-ID windows just before live filtering. A satisfied collector can end the walk.

The lazy path still reserves the full word array and per-term selection indices. Delayed decode helps only if the caller can stop or skip work. Java also keeps large terms lazy but uses its builder and disjunction approximation.

**Compared paths** · BooleanScorer, MultiTermQueryConstantScoreBlendedWrapper ↔ exec/multi_term.rs:751–884, lib.rs:671–806

**Commits** · `019d7d589`, `ccb9ae7c5`

- multi_term.rs L751 (`crates/lucene-search/src/exec/multi_term.rs#L751`) · M75065

<a id="stream-union_test_intent"></a>
## Union test intent

One fixture combines a universal prefix term and 40000 suffixes, asserting first hits, a counting lower bound and a block decode ceiling. Another checks the retained frequency multiset, equal-cost eviction, low-cost rejection and exactly one disposition per input.

Test source only. A universal term may trigger the dense shortcut. The fixture alone does not isolate all lazy-union gates or prove throughput.

**Compared paths** · MultiTermQueryConstantScoreBlendedWrapper thresholds ↔ exec/multi_term.rs:896–979

**Commits** · `019d7d589`, `956084f52`

- multi_term.rs L896 (`crates/lucene-search/src/exec/multi_term.rs#L896`) · M75066, M75067

<a id="stream-substring_entry"></a>
## Substring entry

There is no corresponding Lucene core Substring90 scorer. The opt-in extension asks a segment index for trigram candidate blocks, distinguishes all blocks from an empty list, and wraps a block scorer with a constant score. Without an index it walks binary values and stores matching IDs.

Fallback storage is proportional to matches and setup scans the populated values. This is extension behavior, separate from a Java indexed wildcard query.

**Compared paths** · Native Substring90 extension, extended_query.rs:1138–1213 ↔ exec/substring.rs:23–68

**Commits** · `cd0e5770f`

- substring.rs L23 (`crates/lucene-search/src/exec/substring.rs#L23`) · M75497

<a id="stream-substring_scheduling"></a>
## Substring scheduling

A scorer reuses block, hits and scratch buffers. A filtered candidate vector supports partition-point skips. The all-block mode uses arithmetic. Prefetch announces available blocks and advances the announcement frontier by at least one, constructing up to 4096 temporary IDs in the implicit case.

Binary search is over the remaining explicit list. Arithmetic skips use the block shift. Announcing a read does not prove data became resident.

**Compared paths** · Native extension, lucene-codecs substring ↔ exec/substring.rs:91–160

**Commits** · `cd0e5770f`, `c20b8b64f`

- substring.rs L91 (`crates/lucene-search/src/exec/substring.rs#L91`) · M75498, M75499, M75500, M75501, M75502

<a id="stream-substring_iteration"></a>
## Substring iteration

Rust drains buffered hits before reading a new candidate. Optional reservation releases the prior permit before acquiring the next one. Advance retains the block when its final hit can still satisfy the target. Cost multiplies block count by block size with saturation. Score and maximum are supplied by the surrounding constant scorer.

Candidate blocks can contain no accepted values. Cost is an upper estimate of candidate space. Trace covers one scorer, excluding any shared index allocation.

**Compared paths** · Native extension, binary value verification ↔ exec/substring.rs:163–236

**Commits** · `cd0e5770f`, `28f34c2c9`

- substring.rs L163 (`crates/lucene-search/src/exec/substring.rs#L163`) · M75503, M75504, M75505, M75506, M75507, M75508, M75509

<a id="stream-simpletext_phrase"></a>
## Simpletext phrase

Empty phrases return absent. A single term delegates. Longer phrases require positions and seek each term, prefer global statistics and choose impacts for TopScores. The builder sorts exact terms with slot metadata and normalizes offsets relative to the first, retaining repetition information for sloppy cases.

One cursor and statistics entry per term. This code uses the supplied norm map. Its offset-aware behavior does not establish the behavior of separate direct helpers.

**Compared paths** · PhraseQuery.java:520–548, ExactPhraseMatcher ↔ exec/build/simpletext.rs:9–116

**Commits** · `ac04e49f8`, `cf85e49ba`

- simpletext.rs L9 (`crates/lucene-search/src/exec/build/simpletext.rs#L9`) · M74191

<a id="stream-simpletext_term"></a>
## Simpletext term

The term path handles missing fields and seek misses, requests frequencies only for nonconstant scoring, and requests impacts for competitive scoring. Constant and filter legs bypass similarity construction. Other modes use supplied similarity statistics or default IDF.

The default leg receives a conservative float maximum. Local statistics are used when no global entry is present. Codec access costs differ from binary postings.

**Compared paths** · TermQuery.TermWeight ↔ exec/build/simpletext.rs:121–197

**Commits** · `ac04e49f8`, `847767c22`

- simpletext.rs L121 (`crates/lucene-search/src/exec/build/simpletext.rs#L121`) · M74192

<a id="stream-simpletext_test_intent"></a>
## Simpletext test intent

The helpers decode fixture bytes and score bits and collect after two-phase confirmation. The manifest reader covers codec, postings and deep families, flushed and merged layouts, equal position ordering, suppressed thresholds on nested terms, document outputs, errors, competitive hits and bounds with an unchanged document cursor.

The source includes minimum comparison counts and tie-order assertions. None was executed. The external postings fixture constructs norms separately.

**Compared paths** · PhraseQuery, Scorer.advanceShallow ↔ exec/build/simpletext/tests.rs:9–360

**Commits** · `cf85e49ba`

- tests.rs L9 (`crates/lucene-search/src/exec/build/simpletext/tests.rs#L9`) · M74187, M74188, M74189, M74190

