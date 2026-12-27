# Fuzzy selection and term expansion attributes

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="attributes-term_boost_contract"></a>
## Term boost contract

Java stores a mutable per-term float, resets to one, copies through the interface and reflects the boost. Rust fuzzy expansion stores the raw value with each term. The analyzed query builder documents a fixed token default of one.

Fuzzy term weighting and analyzed token weighting are separate concerns. These methods establish the attribute contract only.

**Compared paths** · BoostAttribute.java:40–43, BoostAttributeImpl.java:30–53 ↔ multi_term_expansion.rs:82–94, query_builder.rs:12–32

**Commits** · `c9a7ce4ed`, `d9ebb7885`

- BoostAttribute.java L40 (`java/core/src/java/org/apache/lucene/search/BoostAttribute.java#L40`) · M19345, M19346
- BoostAttributeImpl.java L30 (`java/core/src/java/org/apache/lucene/search/BoostAttributeImpl.java#L30`) · M19347, M19348, M19349, M19350, M19351

<a id="attributes-competitive_feedback"></a>
## Competitive feedback

Java exposes a mutable pair of boost and competitive bytes, resets to negative infinity and null, reflects both and copies the reference. Rust stores an optional owned pair. Publishing the new bottom clones the boundary bytes.

Earlier leaves can affect a later leaf even without a local full queue. Ownership adds a copy proportional to the term length on publication.

**Compared paths** · MaxNonCompetitiveBoostAttribute and implementation, FuzzyTermsEnum.java:166–173 ↔ multi_term_expansion.rs:236–279,410–448

**Commits** · `c9a7ce4ed`, `3d1a25bae`

- MaxNonCompetitiveBoostAttribute.java L39 (`java/core/src/java/org/apache/lucene/search/MaxNonCompetitiveBoostAttribute.java#L39`) · M20669, M20670, M20671, M20672
- MaxNonCompetitiveBoostAttributeImpl.java L33 (`java/core/src/java/org/apache/lucene/search/MaxNonCompetitiveBoostAttributeImpl.java#L33`) · M20673, M20674, M20675, M20676, M20677, M20678, M20679
- FuzzyTermsEnum.java L166 (`java/core/src/java/org/apache/lucene/search/FuzzyTermsEnum.java#L166`) · M20181, M20182

<a id="attributes-fuzzy_input"></a>
## Fuzzy input

Both default to two edits, a zero prefix, transpositions and fifty selected terms. Java checks edits and a positive expansion count at construction. Rust builders use unsigned settings and validate edits above two in check. The field and bytes are directly available.

Direct Rust construction can precede validation. The observed zero-cap behavior is documented in tests.rs:1334. A custom Java rewrite may have other limits.

**Compared paths** · FuzzyQuery.java:60–168,212 ↔ query.rs:205–280

**Commits** · `776c0d23d`, `ab9283754`, `2c2c56f54`

- FuzzyQuery.java L60 (`java/core/src/java/org/apache/lucene/search/FuzzyQuery.java#L60`) · M20160, M20161, M20162, M20163, M20164, M20165, M20166, M20167, M20168, M20173
- query.rs L223 (`crates/lucene-search/src/query.rs#L223`) · M79049, M79050, M79051, M79052, M79053, M79054

<a id="attributes-fuzzy_identity_and_display"></a>
## Fuzzy identity and display

Java display prints field when needed, text and edit limit. Its identity also includes prefix, transpositions, expansions and superclass state. Rust derives equality and hash over the stored parameters. Java legacy similarity conversion handles zero specially and clamps edit counts to two.

The display string cannot substitute for the query key. The Rust native constructor accepts edit counts directly. Parser conversion is outside this group.

**Compared paths** · FuzzyQuery.java:216–271 ↔ query.rs:205–212

**Commits** · `776c0d23d`, `ab9283754`

- FuzzyQuery.java L216 (`java/core/src/java/org/apache/lucene/search/FuzzyQuery.java#L216`) · M20174, M20175, M20176, M20177

<a id="attributes-fuzzy_automata"></a>
## Fuzzy automata

Java exposes an automaton to an accepted field and uses a single-term enum at zero edits. Otherwise delegated constructors share a lazy automata set and term length via attributes. Clearing invalidates the set, copying and reflection are unsupported, and the exception retains the cause. Rust passes a fuzzy visitor predicate and reuses one FuzzyMatch across a leaf collection.

The automaton interface and error contracts do not map one for one. This group concerns enumeration setup, excluding codec internals.

**Compared paths** · FuzzyQuery.java:171–209, FuzzyTermsEnum.java:94–160,355–414 ↔ query_visitor.rs:491, multi_term_expansion.rs:170–188,484–502

**Commits** · `c9a7ce4ed`, `3d1a25bae`

- FuzzyQuery.java L171 (`java/core/src/java/org/apache/lucene/search/FuzzyQuery.java#L171`) · M20169, M20170, M20171, M20172
- FuzzyTermsEnum.java L94 (`java/core/src/java/org/apache/lucene/search/FuzzyTermsEnum.java#L94`) · M20178, M20179, M20180, M20200, M20201, M20202, M20203, M20204, M20205, M20206, M20207, M20208, M20209

<a id="attributes-lookup_forwarding"></a>
## Lookup forwarding

Java forwards frequency, posting, impact, state, ordinal, current-term and seek operations to the active enumeration and exposes its shared attributes. Rust retrieves bytes and a seek state together, stores selected states when requested and can reuse those states when opening postings.

These are constant forwarding operations around underlying codec work. An internal state passing path does not imply the full general Java seek interface is available.

**Compared paths** · FuzzyTermsEnum.java:284–347 ↔ multi_term_expansion.rs:376–448,624–679

**Commits** · `c9a7ce4ed`, `d58091e01`

- FuzzyTermsEnum.java L284 (`java/core/src/java/org/apache/lucene/search/FuzzyTermsEnum.java#L284`) · M20187, M20188, M20189, M20190, M20191, M20192, M20193, M20194, M20195, M20196, M20197, M20198, M20199

<a id="attributes-edit_tightening"></a>
## Edit tightening

Both lower the edit budget according to maximum possible similarity and byte order on ties. Java queues a changed bottom, seeks from the prior automaton floor and checks smaller edit distances. Rust reuses the walk distance, publishes changes after successful offers and tightens the ongoing intersection. An unset bottom and empty query force zero edits in Rust.

A tie on a later leaf must still allow lexically earlier terms. Timing of budget changes affects enumerated work. This is not a proof of all Unicode transitions.

**Compared paths** · FuzzyTermsEnum.java:176–281 ↔ multi_term_expansion.rs:259–279,376–448

**Commits** · `c9a7ce4ed`, `d58091e01`

- FuzzyTermsEnum.java L176 (`java/core/src/java/org/apache/lucene/search/FuzzyTermsEnum.java#L176`) · M20183, M20184, M20185, M20186
- multi_term_expansion.rs L259 (`crates/lucene-search/src/multi_term_expansion.rs#L259`) · M78675, M78678

<a id="attributes-rewrite_policy"></a>
## Rewrite policy

Java binds size to rewrite identity and limits the blended Boolean builder by the searcher clause cap. Term states and truncated weights pass to the builder. Rust creates a sorted collector with the requested size and the pattern length and edit budget.

The usual fifty-entry limit is well below the Java default clause cap. Large settings have a different effective limit.

**Compared paths** · TopTermsRewrite.java:46–65,175–188, MultiTermQuery.java:207–236 ↔ multi_term_expansion.rs:244–252

**Commits** · `ab9283754`, `c9a7ce4ed`

- TopTermsRewrite.java L46 (`java/core/src/java/org/apache/lucene/search/TopTermsRewrite.java#L46`) · M21754, M21755, M21756, M21761, M21762
- MultiTermQuery.java L207 (`java/core/src/java/org/apache/lucene/search/MultiTermQuery.java#L207`) · M20812, M20813, M20814, M20815, M20816
- multi_term_expansion.rs L244 (`crates/lucene-search/src/multi_term_expansion.rs#L244`) · M78674

<a id="attributes-competitive_selection"></a>
## Competitive selection

Java resets its assertion-order sentinel per enum, uses a bounded heap with a visited map and recycles evicted state. Rust rejects losers at the tail, partitions a sorted vector, accumulates identical terms and their states, and inserts winners at the partition. Both prefer higher boosts then earlier bytes.

Binary search bounds comparisons, but moving existing vector entries depends on insertion position. Java sorts final terms by bytes, while the Rust queue retains competitive order. Summation order deserves separate treatment.

**Compared paths** · TopTermsRewrite.java:61–173,195–203 ↔ multi_term_expansion.rs:284–351

**Commits** · `c9a7ce4ed`, `3d1a25bae`

- TopTermsRewrite.java L61 (`java/core/src/java/org/apache/lucene/search/TopTermsRewrite.java#L61`) · M21757, M21758, M21759, M21760, M21763, M21764
- multi_term_expansion.rs L284 (`crates/lucene-search/src/multi_term_expansion.rs#L284`) · M78676

<a id="attributes-single_leaf_and_instrumentation"></a>
## Single leaf and instrumentation

The ordinary single-leaf wrapper enables pruning. Instrumentation validates the query, builds the matcher and collector, and returns both the selection and final edit budget. A separate adapter clones selected terms for inspection.

Extra clones belong to instrumentation. No benchmark was run. Disabling pruning changes enumeration effort.

**Compared paths** · FuzzyTermsEnum.next and TopTermsRewrite ↔ multi_term_expansion.rs:145–188,540–556

**Commits** · `c9a7ce4ed`, `3d1a25bae`

- multi_term_expansion.rs L145 (`crates/lucene-search/src/multi_term_expansion.rs#L145`) · M78670, M78671, M78672, M78683

<a id="attributes-in_memory_terms"></a>
## In memory terms

The in-memory path tests sorted byte slices with the full edit limit, gives each term unit document frequency and reuses selection. It emits owned selected bytes without states.

This loop lacks feedback to an on-disk dictionary walker. It scans its supplied iterator even after the queue fills.

**Compared paths** · TopTermsRewrite.collect ↔ multi_term_expansion.rs:193–206,358–368

**Commits** · `17879c70d`, `c9a7ce4ed`

- multi_term_expansion.rs L193 (`crates/lucene-search/src/multi_term_expansion.rs#L193`) · M78673, M78677

<a id="attributes-reader_blending"></a>
## Reader blending

One collector processes all leaves. Repeated winners accumulate frequency, saved segment states are optional, and the maximum selected document frequency is paired with the supplied reader field count. Conversion to collection statistics clones the selected bytes and boosts.

Final selection storage depends on retained terms and their participating leaves. Statistics-only conversion omits saved states.

**Compared paths** · TopTermsRewrite.java:106–173, BlendedTermQuery.rewrite ↔ multi_term_expansion.rs:453–515

**Commits** · `c9a7ce4ed`, `d58091e01`

- multi_term_expansion.rs L453 (`crates/lucene-search/src/multi_term_expansion.rs#L453`) · M78679, M78680, M78681, M78682

<a id="attributes-constant_expansion_ids"></a>
## Constant expansion ids

The three pattern helpers intersect the dictionary, collect matching bytes, fetch documents by term, check live bits and union into a sorted bitset result. The explicit set walks its supplied terms. Missing fields return empty lists.

The pattern helpers retain all matched term bytes before opening postings. See S29 for relevant counting routes. Other scorer-tree paths may stream.

**Compared paths** · PrefixQuery, WildcardQuery, RegexpQuery, TermInSetQuery ↔ multi_term_expansion.rs:13–79,809–871

**Commits** · `eb76a889c`, `3d1a25bae`

- multi_term_expansion.rs L13 (`crates/lucene-search/src/multi_term_expansion.rs#L13`) · M78668, M78669, M78687, M78688

<a id="attributes-fuzzy_hits"></a>
## Fuzzy hits

The ID helper unions locally selected live postings. Bulk scoring requires document input, uses global selection when present, clamps boosts and opens lazy term legs against a blended IDF. The score-map helper accumulates live posting triples, sorts them for ascending norm access when needed, then adds contributions by document.

A materialized path can retain one triple per contributing posting in addition to the result map. Do not project this cost onto the lone fuzzy bulk path. Negative boosts are truncated at scoring.

**Compared paths** · TopTermsRewrite.java:159–171, BlendedTermQuery ↔ multi_term_expansion.rs:582–605,624–679,710–795

**Commits** · `776c0d23d`, `7867edc49`, `eb76a889c`

- multi_term_expansion.rs L582 (`crates/lucene-search/src/multi_term_expansion.rs#L582`) · M78684, M78685, M78686

