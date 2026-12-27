# Java disjunctions, matches and fixed scores

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jnext-jnext-term-source"></a>
## Jnext term source

Java checks every field then advances an index yielding borrowed bytes until null. Rust supplies one field separately with a slice of term byte vectors.

Java validates in one pass. The Rust synonym adapter copies bytes and exposes no additional per-term field.

**Compared paths** · DisjunctionMatchesIterator.java:47–74, SynonymQuery.java:236–244 and matches.rs:994–1005,1123–1129

**Commits** · `4f0de322b`, `d4f3ac57c`

- DisjunctionMatchesIterator.java L47 (`java/core/src/java/org/apache/lucene/search/DisjunctionMatchesIterator.java#L47`) · M19638, M19639, M19640

<a id="jnext-jnext-term-probe"></a>
## Jnext term probe

Java seeks terms, reuses postings on misses and saves the first matching cursor and remaining source. Rust expands terms into vectors and obtains matching document occurrences. Both represent no hits by absence.

Java probe work depends on the first successful seek. The Rust representation depends on expansion size and occurrence count. Query execution is separate.

**Compared paths** · DisjunctionMatchesIterator.java:82–101,115–122 and matches.rs:571–574,674–720,966–975,994–1010, lib.rs:575–606,613–629

**Commits** · `4f0de322b`, `17879c70d`, `2a4b81b4a`

- DisjunctionMatchesIterator.java L82 (`java/core/src/java/org/apache/lucene/search/DisjunctionMatchesIterator.java#L82`) · M19641, M19642

<a id="jnext-jnext-term-iterator"></a>
## Jnext term iterator

First movement in Java finishes remaining seeks and starts a merge. Rust holds shared occurrence arrays, builds four integers per interval and merges lists through a field factory, probed on construction and invoked on field requests.

Java can reuse its initially probed iterator. Repeated requests get fresh cursors.

**Compared paths** · DisjunctionMatchesIterator.java:124–149, MatchesUtils.java:106–141 and matches.rs:125–159,302–311,1010–1024

**Commits** · `4f0de322b`, `d4f3ac57c`

- DisjunctionMatchesIterator.java L124 (`java/core/src/java/org/apache/lucene/search/DisjunctionMatchesIterator.java#L124`) · M19643, M19644

<a id="jnext-jnext-term-access"></a>
## Jnext term access

The wrapper delegates positions, offsets, subordinate matches and query. Rust terms read the last emitted interval and share the parent query. A term has no submatches.

Constant access after a successful move. Missing offsets use negative sentinels.

**Compared paths** · DisjunctionMatchesIterator.java:151–179 and matches.rs:61–74,293–346,500–520

**Commits** · `4f0de322b`

- DisjunctionMatchesIterator.java L151 (`java/core/src/java/org/apache/lucene/search/DisjunctionMatchesIterator.java#L151`) · M19645, M19646, M19647, M19648, M19649, M19650

<a id="jnext-jnext-disjunction-init"></a>
## Jnext disjunction init

Both bypass merging for zero or one input. Otherwise prime nonempty children and insert by start then end position, using offsets when both starts are missing. Equal intervals satisfy the less-than predicate.

O(k log k) insertion bound and O(k) heap for k children. Ties depend on heap order.

**Compared paths** · DisjunctionMatchesIterator.java:182–216 and matches.rs:222–230,378–444

**Commits** · `4f0de322b`

- DisjunctionMatchesIterator.java L182 (`java/core/src/java/org/apache/lucene/search/DisjunctionMatchesIterator.java#L182`) · M19651, M19652, M19653

<a id="jnext-jnext-disjunction-move"></a>
## Jnext disjunction move

Initial movement exposes the primed root. Subsequent movement advances that child, pops it if exhausted and restores the root when entries remain. Rust swaps in the last slot and repeats downward repair after a pop.

O(log k) heap work beyond traversal of the child. Overlapping and repeated intervals remain.

**Compared paths** · DisjunctionMatchesIterator.java:218–232 and matches.rs:445–499

**Commits** · `4f0de322b`

- DisjunctionMatchesIterator.java L218 (`java/core/src/java/org/apache/lucene/search/DisjunctionMatchesIterator.java#L218`) · M19654

<a id="jnext-jnext-disjunction-access"></a>
## Jnext disjunction access

Positions, offsets, subordinate matches and query all delegate to the same current root. Rust uses mutable access for subordinate matches.

O(1) dispatch before child costs. Requires successful positioning.

**Compared paths** · DisjunctionMatchesIterator.java:234–262 and matches.rs:414–426,500–520

**Commits** · `4f0de322b`

- DisjunctionMatchesIterator.java L234 (`java/core/src/java/org/apache/lucene/search/DisjunctionMatchesIterator.java#L234`) · M19655, M19656, M19657, M19658, M19659, M19660

<a id="jnext-jnext-float-features"></a>
## Jnext float features

Java starts empty, grows both arrays together without preserving content and stably compacts live pairs. Rust clears reusable vectors and fills aligned IDs and features. Default scoring checks live bits before appending.

Linear in visited entries. Default Rust postings and score batches hold up to 16 and 64 entries respectively.

**Compared paths** · DocAndFloatFeatureBuffer.java:43–64 and reader/mod.rs:161–187, bulk_scorer.rs:103–108, exec/mod.rs:301–323

**Commits** · `240c10cf7`, `7867edc49`, `fdcbd8d08`

- DocAndFloatFeatureBuffer.java L43 (`java/core/src/java/org/apache/lucene/search/DocAndFloatFeatureBuffer.java#L43`) · M19714, M19715, M19716

<a id="jnext-jnext-double-accumulator"></a>
## Jnext double accumulator

Java separates preserving and discardable growth of parallel arrays. Copy widens floats. Rust clears and extends vectors or fuses copy with filtering. It narrows accumulated doubles into a reusable collector buffer.

Linear in batch length. Capacity can persist across batches.

**Compared paths** · DocAndScoreAccBuffer.java:41–76 and bulk_scorer.rs:110–153

**Commits** · `7867edc49`, `bf7a187ff`, `9654d22a9`

- DocAndScoreAccBuffer.java L41 (`java/core/src/java/org/apache/lucene/search/DocAndScoreAccBuffer.java#L41`) · M19717, M19718, M19719, M19720

<a id="jnext-jnext-fixed-create"></a>
## Jnext fixed create

Java stores arrays, visited count, maximum, reader identity and optional explainer. Its factories save the first ranked score before sorting by ID and locating leaf starts. Rust sorts pairs, partitions IDs at each base and appends docs.len().

O(k log k + L log(k+1)) sorting and search bound for k hits and L leaves plus linear storage. Equal adjacent starts denote an empty leaf.

**Compared paths** · DocAndScoreQuery.java:62–87,231–276 and extended_query.rs:858–912, vector_query.rs:2695–2709

**Commits** · `b1446c567`, `e795e7001`, `d584d7192`

- DocAndScoreQuery.java L62 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L62`) · M19722, M19723, M19743, M19744, M19745

<a id="jnext-jnext-fixed-ownership"></a>
## Jnext fixed ownership

Java checks reader identity before creating a cacheable weight. Rust binds reader-derived results, checks a common identity in preflight and conditions cache eligibility on compatibility. Mixed contexts receive a fresh unmatched identity.

The preflight scans leaves once for bound results. Rust separately admits detached host lists.

**Compared paths** · DocAndScoreQuery.java:89–95,194–199 and extended_query.rs:900–927, rescorer.rs:969–989,1032–1048, segment_cacheable.rs:79–80

**Commits** · `b1446c567`, `d584d7192`

- DocAndScoreQuery.java L89 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L89`) · M19724, M19737

<a id="jnext-jnext-fixed-explain"></a>
## Jnext fixed explain

Java binary searches global IDs, scales hits and optionally calls the originator on a same-reader miss before giving a generic top-N message. Rust generic extended explanation resolves the live leaf results then seeks the document.

Logarithmic comparisons in Java before a hook. The Rust route works over the matching leaf results and has no corresponding hook on its fixed list.

**Compared paths** · DocAndScoreQuery.java:33–37,96–112 and explain.rs:661–675, exec/extended.rs:2784–2823

**Commits** · `b1446c567`, `7a12cb212`

- DocAndScoreQuery.java L36 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L36`) · M19721, M19725

<a id="jnext-jnext-fixed-leaf"></a>
## Jnext fixed leaf

Java subtracts consecutive starts by leaf ordinal for count and suppresses an empty scorer. Rust finds the base, localizes IDs, omits empty results, checks the final ID against maxDoc and prepares scores only as needed.

Linear Rust base lookup plus work proportional to leaf hits. Java has a direct count override.

**Compared paths** · DocAndScoreQuery.java:114–128,190–192 and extended_query.rs:929–936, exec/extended.rs:2729–2762, weight_count.rs:7–22

**Commits** · `b1446c567`, `d584d7192`, `550d0adf5`

- DocAndScoreQuery.java L114 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L114`) · M19726, M19727

<a id="jnext-jnext-fixed-cursor"></a>
## Jnext fixed cursor

Both share a current index between iterator and scorer, return minus one before movement and NO_MORE_DOCS on exhaustion. Java subtracts docBase at access. Rust stores local IDs and partitions the remaining suffix for advance.

Unit next cost and leaf cardinality estimate. Rust advance uses logarithmic comparisons while Java uses slowAdvance.

**Compared paths** · DocAndScoreQuery.java:130–158,170–189 and exec/leaf.rs:459–510, extended_query.rs:931–936

**Commits** · `a3e670e82`, `b1446c567`

- DocAndScoreQuery.java L130 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L130`) · M19728, M19729, M19730, M19731, M19732, M19735, M19736

<a id="jnext-jnext-fixed-scores"></a>
## Jnext fixed scores

Java multiplies the global maximum and current score by the boost at access. Rust multiplies scores on construction and folds a leaf maximum from zero before constant-time reads.

Linear setup for scored Rust hits. Compare ordinary finite nonnegative scores. Unscored lists carry no scores.

**Compared paths** · DocAndScoreQuery.java:160–168 and exec/extended.rs:2756–2761, exec/leaf.rs:468–478,511–519

**Commits** · `b1446c567`, `a3e670e82`

- DocAndScoreQuery.java L160 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L160`) · M19733, M19734

<a id="jnext-jnext-fixed-metadata"></a>
## Jnext fixed metadata

Java reports visited work, describes hit count and maximum and visits a leaf. Rust identifies a DocAndScoreQuery and dispatches a generic leaf. Rescore tracks original_count on its separate result object.

Metadata access is constant aside from formatting. Original matched count is distinct from vector graph visit count.

**Compared paths** · DocAndScoreQuery.java:201–213 and extended_query.rs:224,858–874, query_visitor.rs:509–585, rescorer.rs:1050–1057,1145–1154

**Commits** · `b1446c567`, `01ac19e45`, `b50ad70cb`

- DocAndScoreQuery.java L201 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L201`) · M19738, M19739, M19740

<a id="jnext-jnext-fixed-identity"></a>
## Jnext fixed identity

Java equality and hash include reader identity, docs and scores, excluding the explainer. Rust derived equality and structural hashing also include bases and starts.

Linear hash input with respect to stored arrays. Detached queries need their own leaf mapping. Float edge cases are separate.

**Compared paths** · DocAndScoreQuery.java:215–229 and extended_query.rs:861–879, query/partial.rs:146–150

**Commits** · `b1446c567`, `d584d7192`, `3f59e1f06`

- DocAndScoreQuery.java L215 (`java/core/src/java/org/apache/lucene/search/DocAndScoreQuery.java#L215`) · M19741, M19742

<a id="jnext-jnext-empty-set"></a>
## Jnext empty set

Java EMPTY immediately exhausts, supplies no random access and reports zero bytes. Rust Empty likewise exhausts with zero cost. Its memory accounting includes the enum itself and no owned heap.

Constant time and storage. Facet accounting and Java singleton accounting differ.

**Compared paths** · DocIdSet.java:29–50 and lucene-facet/facets_collector.rs:47–64,89–99,110–133,162–167

**Commits** · `0c4506da7`

- DocIdSet.java L33 (`java/core/src/java/org/apache/lucene/search/DocIdSet.java#L33`) · M19746, M19747, M19748

<a id="jnext-jnext-all-set"></a>
## Jnext all set

Java all(maxDoc) wraps a range iterator and all-matching bits and reports one integer. Rust AllDocs tracks the current ID and exclusive bound, tests range membership and exposes the full run end.

Constant time membership and advance without allocating a bitmap. The Java factory is deprecated.

**Compared paths** · DocIdSet.java:57–76 and exec/leaf.rs:408–453

**Commits** · `a3e670e82`, `6c3eb8f69`

- DocIdSet.java L57 (`java/core/src/java/org/apache/lucene/search/DocIdSet.java#L57`) · M19749, M19750, M19751, M19752

<a id="jnext-jnext-set-api"></a>
## Jnext set api

Java permits an absent iterator for empty and defaults random access to unavailable. Rust facet iteration dispatches to empty, sorted array or bitset. Scorers signal unavailable membership with None.

No random access says nothing about emptiness. Array iteration consumes IDs sequentially and bitsets seek the next set bit.

**Compared paths** · DocIdSet.java:78–107 and exec/mod.rs:188–208, lucene-facet/facets_collector.rs:47–73,117–168

**Commits** · `6c3eb8f69`, `0c4506da7`

- DocIdSet.java L82 (`java/core/src/java/org/apache/lucene/search/DocIdSet.java#L82`) · M19753, M19754

<a id="jnext-jnext-bulk-contract"></a>
## Jnext bulk contract

The Java abstract class defines construction and bounded iteration with accept bits and a collector. Rust dispatches by bulk shape, positions to min, respects the exclusive max and live set, and returns a resume document.

Default work scales with visited candidates. Constant runs, batches and bitsets have separate shortcuts.

**Compared paths** · DocIdSetBulkIterator.java:26–33 and exec/bulk.rs:279–307,889–989

**Commits** · `a3e670e82`, `27765482a`, `482574045`

- DocIdSetBulkIterator.java L26 (`java/core/src/java/org/apache/lucene/search/DocIdSetBulkIterator.java#L26`) · M19755, M19756

<a id="jnext-jnext-stream-consume"></a>
## Jnext stream consume

Java unbounded consumption delegates to exclusive NO_MORE_DOCS. Rust delivers increasing IDs by collector calls or runs with exclusive end, with per-document callbacks as the default for a range.

Linear default work. Rust conveys the stream contract through scorer state and collector methods.

**Compared paths** · DocIdStream.java:30–46 and collector.rs:218–229, exec/bulk.rs:965–988,1063–1079

**Commits** · `482574045`, `fdcbd8d08`, `a3e670e82`

- DocIdStream.java L30 (`java/core/src/java/org/apache/lucene/search/DocIdStream.java#L30`) · M19774, M19775, M19776

<a id="jnext-jnext-stream-count"></a>
## Jnext stream count

Java defines a distinct bounded terminal count operation and an exhaustion wrapper. Rust probes add_hits with zero and uses word cardinalities for an accepting collector, incorporating live masks.

Bitset count scales in covered words. Ineligible collectors need regular collection.

**Compared paths** · DocIdStream.java:49–59 and collector.rs:197–205, exec/bulk.rs:522–534,609–621,1246–1268

**Commits** · `476e4c72a`, `ed0f96664`

- DocIdStream.java L49 (`java/core/src/java/org/apache/lucene/search/DocIdStream.java#L49`) · M19777, M19778

<a id="jnext-jnext-stream-transfer"></a>
## Jnext stream transfer

Java supplies a nonempty target, optional exclusive limit and conservative remaining predicate. Rust clears reusable parallel vectors, appends up to 64 live exact matches with zero score in its default unscored batch and leaves the cursor at the next candidate.

Zero returned entries ends the current range. The Rust internal interface carries the cursor directly. Child overrides can vary batch size.

**Compared paths** · DocIdStream.java:61–81 and exec/mod.rs:223–241,325–352, exec/bulk.rs:965–977

**Commits** · `fa28d6987`, `fdcbd8d08`

- DocIdStream.java L66 (`java/core/src/java/org/apache/lucene/search/DocIdStream.java#L66`) · M19779, M19780, M19781

<a id="jnext-jnext-score-code"></a>
## Jnext score code

Both place sortable float bits in the high word and MAX_INT minus document ID in the low word. Rust canonicalizes NaNs before packing and recovers the score by reversing the sortable bit transform.

Fixed work per code. Natural signed comparison favors high score then low nonnegative document ID.

**Compared paths** · DocScoreEncoder.java:27–37 and collector.rs:401–448

**Commits** · `074781688`, `d5797a763`

- DocScoreEncoder.java L31 (`java/core/src/java/org/apache/lucene/search/DocScoreEncoder.java#L31`) · M19782, M19783

