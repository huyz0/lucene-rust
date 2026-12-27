# Scorer contracts, leaves, existence and sorting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="base-modes"></a>
## Modes

Five collector modes preserve need-for-score and exhaustive flags. Execution maps non-scoring modes together and allows score thresholds only in TopScores. Constant cost.

Field-based competition is a separate collector facility.

**Compared paths** · ScoreMode:49, collector.rs:66, exec/mod.rs:95

**Commits** · `a3e670e82`

- ScoreMode.java L49 (`java/core/src/java/org/apache/lucene/search/ScoreMode.java#L49`) · M21211, M21212, M21213
- collector.rs L68 (`crates/lucene-search/src/collector.rs#L68`) · M72615, M72616
- mod.rs L95 (`crates/lucene-search/src/exec/mod.rs#L95`) · M74985, M74986

<a id="base-contracts"></a>
## Contracts

Rust fuses approximate movement, optional confirmation, cost and score into one interface. Default shallow movement gives no finite boundary. Threshold updates default to a no-op. Java exposes child enumeration separately.

Abstract methods checked as contracts. Implementors must respect monotonically increasing targets. No direct scorer-tree child traversal API inferred.

**Compared paths** · Scorable:28, Scorer:31, exec/mod.rs:114

**Commits** · `a3e670e82`

- Scorable.java L28 (`java/core/src/java/org/apache/lucene/search/Scorable.java#L28`) · M21195, M21197, M21198
- Scorer.java L31 (`java/core/src/java/org/apache/lucene/search/Scorer.java#L31`) · M21214, M21215, M21216, M21217, M21218
- mod.rs L114 (`crates/lucene-search/src/exec/mod.rs#L114`) · M74987, M74988, M74989, M74990, M74991, M74992, M74993, M74994, M74995, M74996, M74997, M74998

<a id="base-runs"></a>
## Runs

Exact runs default to one ID. Confirmed two-phase runs conservatively report the current ID. Optional bit fill, direct membership and constant set shortcuts decline by default. All use constant state.

Exact membership must not promote an unconfirmed approximation. Bulk paths choose whether to use these hooks.

**Compared paths** · DocIdSetIterator:261, TwoPhaseIterator:130, exec/mod.rs:161

**Commits** · `183b4e54f`, `011c784eb`

- DocIdSetIterator.java L261 (`java/core/src/java/org/apache/lucene/search/DocIdSetIterator.java#L261`) · M19773
- TwoPhaseIterator.java L130 (`java/core/src/java/org/apache/lucene/search/TwoPhaseIterator.java#L130`) · M21791
- mod.rs L161 (`crates/lucene-search/src/exec/mod.rs#L161`) · M74999, M75000, M75001, M75002, M75003, M75004, M75005

<a id="base-smoothing"></a>
## Smoothing

Default smoothing is zero. Java term override evaluates zero frequency with the target norm. The Rust Indri consumer preselects only children exposing an Indri boost, mirroring the Java type test, so ordinary terms are excluded there.

Does not prove general similarity callbacks or arbitrary custom scorer smoothing are interchangeable.

**Compared paths** · Scorable:41, TermScorer:107, IndriAndScorer:51, exec/extended/fusion.rs:24, exec/mod.rs:213

**Commits** · `a3e670e82`

- Scorable.java L41 (`java/core/src/java/org/apache/lucene/search/Scorable.java#L41`) · M21196
- TermScorer.java L107 (`java/core/src/java/org/apache/lucene/search/TermScorer.java#L107`) · M21654
- mod.rs L213 (`crates/lucene-search/src/exec/mod.rs#L213`) · M75006, M75007

<a id="base-scalar-batch"></a>
## Scalar batch

Both collect up to 64 live exact hits below the exclusive end by default, leaving the next exact doc positioned. Rust unscored batches supply zero without calling score. Bounded output, potentially many rejected approximations.

Assumes a positioned confirmed first hit. Overrides control their own batch size.

**Compared paths** · Scorer:118, exec/mod.rs:223,301,327

**Commits** · `a3e670e82`, `ccb9ae7c5`

- Scorer.java L118 (`java/core/src/java/org/apache/lucene/search/Scorer.java#L118`) · M21219
- mod.rs L223 (`crates/lucene-search/src/exec/mod.rs#L223`) · M75008, M75009, M75010, M75011, M75012, M75013, M75016, M75017

<a id="base-confirm"></a>
## Confirm

Java adapts and unwraps the two-phase view. Rust exact advance and next call confirm until first success or sentinel. Default batch confirmation advances in ascending order and compares before matching. Linear in rejected candidates.

Batch API requires aligned keep lengths and all-doc approximation. See prior S25 for composition.

**Compared paths** · TwoPhaseIterator:36, exec/mod.rs:280,463

**Commits** · `a3e670e82`, `fa28d6987`

- TwoPhaseIterator.java L36 (`java/core/src/java/org/apache/lucene/search/TwoPhaseIterator.java#L36`) · M21781, M21782, M21783, M21784, M21785, M21786, M21787, M21788, M21789, M21790
- mod.rs L280 (`crates/lucene-search/src/exec/mod.rs#L280`) · M75014, M75015, M75036, M75037, M75038

<a id="base-mask"></a>
## Mask

Java converts candidates to offset bits or masks existing set bits by advancement, with an independent array-capacity bound. Rust distributes analogous loops among callers, with optional exact filter bulk fill and scalar confirmation otherwise.

A comparison of movement contracts and specific users. Each consuming bulk operator chooses storage and alignment.

**Compared paths** · TwoPhaseIterator:147,172, DocIdSetIterator:205,237, exec/bulk.rs:1480,1525, exec/mod.rs:176

**Commits** · `539a5dcf3`, `011c784eb`

- TwoPhaseIterator.java L147 (`java/core/src/java/org/apache/lucene/search/TwoPhaseIterator.java#L147`) · M21792, M21793
- DocIdSetIterator.java L205 (`java/core/src/java/org/apache/lucene/search/DocIdSetIterator.java#L205`) · M19771, M19772

<a id="base-below"></a>
## Below

The Rust terminate-after wrapper checks an exclusive end before advance, clips returned docs, contains and both run ends, and remembers exhaustion. Cost, match verification, scores, shallow bounds and thresholds delegate to the inner object. Constant extra state.

A host extension using the range convention. An untrimmed cost or score maximum can overestimate the remaining range safely.

**Compared paths** · BulkScorer:76, exec/mod.rs:383, top_field.rs:5388

**Commits** · `956ea9448`

- mod.rs L383 (`crates/lucene-search/src/exec/mod.rs#L383`) · M75019, M75020, M75021, M75022, M75023, M75024, M75025, M75026, M75027, M75028, M75029, M75030, M75031, M75032, M75033, M75034, M75035

<a id="base-iterator"></a>
## Iterator

Java keeps a minus-one initial ID and delegates movement and cost through a wrapper. Slow advance walks until target. Rust concrete scorers own position and implement advance, with one delegated call on a forwarding wrapper.

Advance costs depend on underlying cursor. Only valid increasing targets compared.

**Compared paths** · AbstractDocIdSetIterator:31, FilterDocIdSetIterator:28, DocIdSetIterator:124, exec/mod.rs:114, exec/leaf.rs:354

**Commits** · `a3e670e82`

- AbstractDocIdSetIterator.java L31 (`java/core/src/java/org/apache/lucene/search/AbstractDocIdSetIterator.java#L31`) · M19045, M19046
- DocIdSetIterator.java L124 (`java/core/src/java/org/apache/lucene/search/DocIdSetIterator.java#L124`) · M19766, M19767, M19768, M19769, M19770
- FilterDocIdSetIterator.java L28 (`java/core/src/java/org/apache/lucene/search/FilterDocIdSetIterator.java#L28`) · M20078, M20079, M20080, M20081, M20082

<a id="base-all"></a>
## All

Java empty, all and range clamp to bounds, emit runs and fill ranges. Rust AllDocs specializes zero-based intervals. Direct movement, cost, membership and full run end are constant time. The enclosing scorer assigns the score.

Arbitrary nonzero lower bounds and invalid public range arguments are Java API cases outside the Rust AllDocs constructor.

**Compared paths** · DocIdSetIterator:31, exec/leaf.rs:415, exec/build.rs:344

**Commits** · `a3e670e82`

- DocIdSetIterator.java L31 (`java/core/src/java/org/apache/lucene/search/DocIdSetIterator.java#L31`) · M19757, M19758, M19759, M19760, M19761, M19762, M19763, M19764, M19765
- leaf.rs L415 (`crates/lucene-search/src/exec/leaf.rs#L415`) · M74968, M74969, M74970, M74971, M74972, M74973, M74974, M74975, M74976

<a id="base-term-motion"></a>
## Term motion

Rust delegates doc, cost and frequency handling to the postings leg. Ordinary advancement switches to impacts only after a positive eligible threshold. Cheap membership declines with impacts. Bulk filter fill checks the leg is a plain binary filter.

Fused constants use the constant eligibility rule. Cursor cost is an estimate. No assertion of constant-time postings advancement.

**Compared paths** · TermScorer:47, exec/leaf.rs:30, bulk_scorer.rs:980

**Commits** · `a3e670e82`, `e4538b228`, `011c784eb`

- TermScorer.java L47 (`java/core/src/java/org/apache/lucene/search/TermScorer.java#L47`) · M21648, M21649, M21650, M21651, M21652
- leaf.rs L30 (`crates/lucene-search/src/exec/leaf.rs#L30`) · M74916, M74917, M74918, M74919, M74920, M74921, M74922, M74923, M74924, M74929

<a id="base-term-bounds"></a>
## Term bounds

Score and block limits go through the leg. Java filters dead docs before bulk norms and scores. Rust has a separate unscored postings batch and one scored path. Work follows consumed postings plus batch scratch.

Does not certify bounds for custom similarities. PST01 covers the underlying codec refill.

**Compared paths** · TermScorer:116, exec/leaf.rs:97, bulk_scorer.rs:1056,1202

**Commits** · `a3e670e82`, `e4538b228`

- TermScorer.java L116 (`java/core/src/java/org/apache/lucene/search/TermScorer.java#L116`) · M21655, M21656, M21657, M21658
- leaf.rs L97 (`crates/lucene-search/src/exec/leaf.rs#L97`) · M74925, M74926, M74927, M74928, M74930, M74931, M74932

<a id="base-term-driver"></a>
## Term driver

Both advance to min, consume batches below max, apply the current threshold and return the next ID. Rust can send an initial prefix via collect_many while the threshold is zero then rechecks on the tail. Reuses one buffer within the call.

Requires nonnegative term scores. Java can fall back on a competitive collector iterator. Field competitive execution in Rust has another driver.

**Compared paths** · BulkScorer:76, BatchScoreBulkScorer:32, bulk_scorer.rs:1312

**Commits** · `a3e670e82`

- BulkScorer.java L76 (`java/core/src/java/org/apache/lucene/search/BulkScorer.java#L76`) · M19362, M19363
- BatchScoreBulkScorer.java L32 (`java/core/src/java/org/apache/lucene/search/BatchScoreBulkScorer.java#L32`) · M19164, M19165, M19166
- bulk_scorer.rs L1312 (`crates/lucene-search/src/bulk_scorer.rs#L1312`) · M72500, M72501

<a id="base-constant"></a>
## Constant

Both support exact and two-phase inner movement with a fixed score and upper bound. A strictly larger TopScores minimum empties further movement. Rust tracks a local doc, disables membership and run shortcuts on exhaustion, and updates the doc after batch verification.

The current doc is retained until movement. Java replaces a delegate and Rust retains the old cost. No hit difference inferred.

**Compared paths** · ConstantScoreScorer:35,98,117,148, exec/leaf.rs:164

**Commits** · `a3e670e82`, `e4538b228`

- ConstantScoreScorer.java L35 (`java/core/src/java/org/apache/lucene/search/ConstantScoreScorer.java#L35`) · M19536, M19537, M19538, M19539, M19540, M19543, M19544, M19545, M19546, M19547, M19548, M19549, M19550, M19551, M19552
- leaf.rs L164 (`crates/lucene-search/src/exec/leaf.rs#L164`) · M74933, M74934, M74935, M74936, M74937, M74938, M74939, M74940, M74941, M74942, M74943, M74944, M74945, M74946, M74948, M74951, M74952

<a id="base-constant-window"></a>
## Constant window

Java delegates array and bit extraction when synchronized. Rust checks constant bits only for nonemptied exact children, masks starting and live words, extracts the trailing bit repeatedly and advances the inner cursor to resume.

A sparse list or two-phase inner scorer uses the scalar fallback. Batch granularity is treated separately.

**Compared paths** · ConstantScoreScorer:59,72,180, exec/leaf.rs:262,277

**Commits** · `f2aa49404`, `ccb9ae7c5`

- ConstantScoreScorer.java L59 (`java/core/src/java/org/apache/lucene/search/ConstantScoreScorer.java#L59`) · M19541, M19542, M19553
- leaf.rs L262 (`crates/lucene-search/src/exec/leaf.rs#L262`) · M74949, M74950

<a id="base-zero"></a>
## Zero

Java FilterScorer delegates iteration with a score override at the Boolean filter site. Rust ZeroScorer delegates movement, cost, membership, mask, confirmation and shallow advance. Score and bound are zero and cached set scoring is reset to zero.

Only a filter whose contribution must be zero. Generic Java unwrap and arbitrary score delegation are separate.

**Compared paths** · FilterScorer:37, BooleanScorerSupplier:519, exec/leaf.rs:354

**Commits** · `a3e670e82`, `011c784eb`

- FilterScorer.java L37 (`java/core/src/java/org/apache/lucene/search/FilterScorer.java#L37`) · M20099, M20100, M20101, M20102, M20103, M20104
- leaf.rs L354 (`crates/lucene-search/src/exec/leaf.rs#L354`) · M74953, M74954, M74955, M74956, M74957, M74958, M74959, M74960, M74961, M74962, M74963, M74964, M74965, M74966, M74967

<a id="base-doc-list"></a>
## Doc list

Rust materialized fallback verifies ascending order in debug, precomputes a global maximum, stores optional scores and uses partition_point on the remaining suffix. Next is constant time, seek logarithmic in remaining hits, storage linear in hits.

A fallback representation. Determining whether materialization was required depends on its producer.

**Compared paths** · DocIdSetIterator:163, Scorer:79, exec/leaf.rs:469

**Commits** · `a3e670e82`

- leaf.rs L469 (`crates/lucene-search/src/exec/leaf.rs#L469`) · M74977, M74978, M74979, M74980, M74981, M74982, M74983, M74984

<a id="base-dismax-equality"></a>
## Dismax equality

Rust preserves input order but indexes occurrences when needed. Set comparison collapses duplicates, multiset comparison decrements counts. Sorted child digests cost O(n log n) comparisons and preserve multiplicity for dismax. Exact equality compares actual clauses.

Collision buckets and recursively computed digests can cost more. Occurrence equality and segment cache formatting are distinct.

**Compared paths** · DisjunctionMaxQuery:63,347, BooleanQuery:127, query/equality.rs:16,62,100, query.rs:2367

**Commits** · `3f59e1f06`, `7f47ee1f5`

- equality.rs L16 (`crates/lucene-search/src/query/equality.rs#L16`) · M78916, M78917, M78919, M78920, M78921
- query.rs L2367 (`crates/lucene-search/src/query.rs#L2367`) · M79121

<a id="base-dismax-explain"></a>
## Dismax explain

Both explain every child, select matches when any exist and accumulate maximum plus tie times remaining scores in double then narrow once. Space follows explanation subtrees and prior misses until completion.

Input traversal order and text formatting are not guaranteed byte-identical.

**Compared paths** · DisjunctionMaxQuery:215, explain.rs:1708, lib.rs:2084

**Commits** · `7f47ee1f5`

- explain.rs L1708 (`crates/lucene-search/src/explain.rs#L1708`) · M75894
- lib.rs L2084 (`crates/lucene-search/src/lib.rs#L2084`) · M78051

<a id="base-exists-ident"></a>
## Exists ident

The field string is the query identity. Rust owns the string and derives equality and hashing. Java also visits the field conditionally and prints it. Missing source capability has a dedicated error.

No direct equivalence of Java visitor, display output or hash values asserted.

**Compared paths** · FieldExistsQuery:45,85,288, query.rs:369, doc_value_query.rs:770

**Commits** · `41507a9c4`

- FieldExistsQuery.java L45 (`java/core/src/java/org/apache/lucene/search/FieldExistsQuery.java#L45`) · M20045, M20047, M20048, M20049, M20050, M20051, M20057
- query.rs L374 (`crates/lucene-search/src/query.rs#L374`) · M79058

<a id="base-exists-source"></a>
## Exists source

Both prefer norms, then vectors, then DocValues. The DocValues helper covers numeric, binary, sorted and both multiple-value shapes. Rust recognizes empty and universal metadata before expanding an indexed region. Cacheability checks updated DocValues separately.

Binary source and ordinary execution. SimpleText and vectors have their own iterator function. An absent field is distinct from a present unsupported field.

**Compared paths** · FieldExistsQuery:53,164,274, directory_reader.rs:2273,2299, exec/build.rs:476, segment_cacheable.rs:99

**Commits** · `41507a9c4`, `2f9c6853d`

- FieldExistsQuery.java L53 (`java/core/src/java/org/apache/lucene/search/FieldExistsQuery.java#L53`) · M20046, M20053, M20054, M20056
- directory_reader.rs L2273 (`crates/lucene-search/src/directory_reader.rs#L2273`) · M73153, M73154, M73155, M73156
- doc_value_query.rs L657 (`crates/lucene-search/src/doc_value_query.rs#L657`) · M73302, M73305
- build.rs L476 (`crates/lucene-search/src/exec/build.rs#L476`) · M74204

<a id="base-exists-metadata"></a>
## Exists metadata

For valid metadata, the rewrite helper tests every leaf with reader-wide terms for norms and leaf-local evidence otherwise. Count prioritizes vectors or a skipper then undeleted point and term proxies. Universal counts use live documents, uncertain partial counts need scanning.

Calls to the Rust rewrite helper were found in fixtures and tests. Production routing is not inferred. Metadata acquisition can itself open other structures. Missing or malformed metadata requires separate review.

**Compared paths** · FieldExistsQuery:114,219,294, directory_reader.rs:2183,2402, weight_count.rs:159,245,291

**Commits** · `074781688`, `41507a9c4`

- FieldExistsQuery.java L114 (`java/core/src/java/org/apache/lucene/search/FieldExistsQuery.java#L114`) · M20052, M20055, M20058
- directory_reader.rs L868 (`crates/lucene-search/src/directory_reader.rs#L868`) · M73094, M73152, M73157, M73158
- doc_value_query.rs L895 (`crates/lucene-search/src/doc_value_query.rs#L895`) · M73308
- weight_count.rs L161 (`crates/lucene-search/src/weight_count.rs#L161`) · M82774, M82775, M82776, M82777

<a id="base-exists-helpers"></a>
## Exists helpers

Standalone Rust helpers scan live candidate IDs for norms or per-document values, including vector-valued lists for multi-valued fields. Vector source instead visits ordinals and rejects out-of-range mappings. Work follows maxDoc for the first two and vector count for the last.

Separate from the ordinary tree scorer. No production use of these standalone helpers assumed.

**Compared paths** · FieldExistsQuery:168, doc_value_query.rs:683,722,796,834

**Commits** · `eb76a889c`, `41507a9c4`

- doc_value_query.rs L683 (`crates/lucene-search/src/doc_value_query.rs#L683`) · M73303, M73304, M73306, M73307

<a id="base-sort-selection"></a>
## Sort selection

Keyword selectors choose ends or lower and upper middle ordinals. Numeric selection includes raw extremes, type-aware aggregation and half-up rounding toward positive infinity. Decoded columns distinguish missing ordinals from numeric presence bits. Cached access becomes a direct lookup.

Aggregate selectors extend Java core. Opening a cached column and interpreting its selected value must agree on the effective sort type and field.

**Compared paths** · SortedSetSelector, SortedNumericSelector, top_field.rs:492,559,798,1642,2902,2933,2979

**Commits** · `bbdb8ce56`, `e06475fd6`, `e443e4f93`

- top_field.rs L492 (`crates/lucene-search/src/top_field.rs#L492`) · M82196, M82197, M82198, M82210, M82211, M82247, M82288, M82289, M82290

