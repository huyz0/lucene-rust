# Multi-phrase and sloppy matching

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="positional-mpq_builder"></a>
## Mpq builder

Java keeps parallel arrays, copies a builder by slot, checks uniform field and negative slop and derives missing positions from the previous one. Rust owns all terms under a single field, takes u32 slop and generates or clones positions in linear slot time.

Rust explicit constructor checks nonnegative monotone offsets. Builder invariants need separate consideration for direct public field mutations.

**Compared paths** · MultiPhraseQuery.java:62–178 ↔ query.rs:2267–2334

**Commits** · `b1446c567`

- MultiPhraseQuery.java L62 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L62`) · M20755, M20756, M20757, M20758, M20759, M20760, M20761, M20762, M20763, M20764, M20765

<a id="positional-mpq_shape"></a>
## Mpq shape

Empty and single-slot shapes lead to no hits and a SHOULD disjunction respectively. Java visits MUST positions with SHOULD alternatives after field acceptance. Rust term collection copies each field and alternative in traversal order.

Collecting terms for planning and reporting the query structure to a visitor are separate operations.

**Compared paths** · MultiPhraseQuery.java:180–206 ↔ exec/extended.rs:176–182,1048–1064 and query_visitor.rs:435–453

**Commits** · `b1446c567`, `01ac19e45`

- MultiPhraseQuery.java L180 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L180`) · M20766, M20767
- extended.rs L176 (`crates/lucene-search/src/exec/extended.rs#L176`) · M74641

<a id="positional-mpq_weight"></a>
## Mpq weight

Java caches term states by term, gathers scoring statistics per occurrence and resolves each slot locally to one postings stream or a union with optional offsets. Rust collects positive term statistics across slots, builds a similarity scorer and passes repeats and positions to the eager leaf executor.

Cost spans all alternatives even when few contribute to a hit. The offset reporting path runs separately in Rust.

**Compared paths** · MultiPhraseQuery.java:208–315 ↔ exec/extended.rs:57–76,1048–1100

**Commits** · `b1446c567`, `42b0f900b`

- MultiPhraseQuery.java L208 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L208`) · M20768, M20769, M20770
- extended.rs L1048 (`crates/lucene-search/src/exec/extended.rs#L1048`) · M74661

<a id="positional-mpq_text"></a>
## Mpq text

Java renders field, holes, grouped alternatives and optional slop. Rust assembles the phrase text slot by slot. Rendering work includes emitted term text and gap markers.

Display output is separate from identity and from the parser grammar.

**Compared paths** · MultiPhraseQuery.java:318–358 ↔ query_builder.rs:648–680

**Commits** · `902ef1c09`

- MultiPhraseQuery.java L318 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L318`) · M20771

<a id="positional-mpq_identity"></a>
## Mpq identity

Java loops over ordered term arrays for deep hash and equality, also comparing slop and positions. Rust derives equality and hashing on owned field, nested vectors and raw stored positions. Both scale with the stored representation.

Implicit Rust positions have a distinct stored representation from explicit consecutive offsets.

**Compared paths** · MultiPhraseQuery.java:361–404 ↔ query.rs:2266–2334

**Commits** · `3f59e1f06`, `b1446c567`

- MultiPhraseQuery.java L361 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L361`) · M20772, M20773, M20774, M20775, M20776

<a id="positional-mpq_docs"></a>
## Mpq docs

Java queues by current doc and sums costs once. Advancing repeatedly replaces the least cursor. Rust primes each alternative to zero, keys its reverse heap by doc and index, reinserts held cursors and advances lagging heads. Each heap update costs at most logarithmic time in alternative count.

Java exposes the cached iterator cost directly. Rust union is internal to materialization.

**Compared paths** · MultiPhraseQuery.java:429–438,464–497,516–523 ↔ exec/extended.rs:915–949

**Commits** · `071c37174`

- MultiPhraseQuery.java L429 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L429`) · M20777, M20780, M20781, M20782, M20783, M20787, M20788
- extended.rs L915 (`crates/lucene-search/src/exec/extended.rs#L915`) · M74653, M74654

<a id="positional-mpq_positions"></a>
## Mpq positions

Java scans subs once per new frequency request on a doc, doubling a reusable position array and sorting its active range. Rust extracts equal-doc heads, sums frequencies before decode, reads active runs in alternative order, merges two runs linearly and sorts more runs. Both retain duplicate positions.

Working memory depends on summed positions per slot. Rust permits an early exit before loading some slots.

**Compared paths** · MultiPhraseQuery.java:440–462,536–564 ↔ exec/extended.rs:654–665,882–901,953–985

**Commits** · `071c37174`, `f272cb854`

- MultiPhraseQuery.java L440 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L440`) · M20778, M20779, M20789, M20790, M20791, M20792, M20793, M20794
- extended.rs L882 (`crates/lucene-search/src/exec/extended.rs#L882`) · M74652, M74655, M74656, M74657

<a id="positional-mpq_full_postings"></a>
## Mpq full postings

Java light union uses absent offsets and payload. Full union primes one position per active posting on first frequency, then advances or removes the position heap head and delegates metadata to that posting. Rust gathers occurrence records by slot for the target doc and constructs exact or sloppy spans.

Heap state scales with active alternatives. Rust occurrence buffers scale with decoded occurrences. Payload consumption outside Matches is separate.

**Compared paths** · MultiPhraseQuery.java:499–512,573–656 ↔ matches.rs:856–953

**Commits** · `4f0de322b`

- MultiPhraseQuery.java L499 (`java/core/src/java/org/apache/lucene/search/MultiPhraseQuery.java#L499`) · M20784, M20785, M20786, M20795, M20796, M20797, M20798, M20799, M20800, M20801, M20802

<a id="positional-mpq_approx"></a>
## Mpq approx

Rust opens each alternative, repeatedly raises the candidate to the largest document returned by a slot and stops on alignment or exhaustion. The explanation helper checks alignment against one requested target. Java intersects slot iterators in the matcher.

Approximation requires slot presence only. Each full Rust pass touches all slots unless exhaustion ends it.

**Compared paths** · MultiPhraseQuery.java:270–311 and SloppyPhraseMatcher.java:101–102 ↔ exec/extended.rs:988–1041

**Commits** · `071c37174`, `44aa117ec`

- extended.rs L988 (`crates/lucene-search/src/exec/extended.rs#L988`) · M74658, M74659, M74660

<a id="positional-mpq_positional"></a>
## Mpq positional

Rust rebases positions to the first offset, gathers term statistics and repeat metadata and chooses a cursor-backed scorer when inputs and per-term frequencies allow. Exact slots are sorted by position then term before scorer construction. Other shapes use the eager executor.

The cursor-backed branch requires postings input and all local document frequencies above one.

**Compared paths** · PhraseQuery.java:380–396,431–536 ↔ exec/extended.rs:514–592 and exec/phrase.rs:203–250

**Commits** · `b1446c567`, `42b0f900b`, `ac04e49f8`

- extended.rs L514 (`crates/lucene-search/src/exec/extended.rs#L514`) · M74647

<a id="positional-mpq_eager"></a>
## Mpq eager

General Rust path gates aligned documents on live bits. Exact slots load by increasing local frequency. A monotone intersection retains relative starts, stopping on an empty set. Survivors get full positional frequency and optional norm-based score. The DocList stores matching IDs and optional scores.

Memory includes decoded scratch and output proportional to leaf hits. This branch excludes the exact single-wide specialization.

**Compared paths** · MultiPhraseQuery.java:270–311 and ExactPhraseMatcher.java:148–178 ↔ exec/extended.rs:597–701,869–878

**Commits** · `42b0f900b`, `071c37174`

- extended.rs L597 (`crates/lucene-search/src/exec/extended.rs#L597`) · M74648, M74651

<a id="positional-mpq_wide"></a>
## Mpq wide

Rust selects one slot of at least eight distinct alternatives disjoint from remaining slots with no other multi-alternative slot. It reopens the remaining cursors per alternative, counts adjacent pairs directly or intersects starts, sorts emitted tuples by document and sums frequencies before similarity scoring. Java uses the slot union.

Temporary tuple count is the sum of matching documents per alternative before grouping. This path is restricted to zero slop.

**Compared paths** · MultiPhraseQuery.java:270–311,440–457 and ExactPhraseMatcher.java:148–178 ↔ exec/extended.rs:708–865

**Commits** · `071c37174`, `fe1398d96`

- extended.rs L708 (`crates/lucene-search/src/exec/extended.rs#L708`) · M74649, M74650

<a id="positional-mpq_freq_offsets"></a>
## Mpq freq offsets

Rust passes raw lists with explicit offsets for repeated sloppy terms. Otherwise it maps off-grid positions by slot minus offset using widened arithmetic with i32 saturation, borrows unchanged lists and dispatches exact or sloppy counting. Slice descriptors use the stack through eight slots.

Shift work scales with occurrences in changed slots. Extreme arithmetic and duplicate positions need separate consideration.

**Compared paths** · ExactPhraseMatcher.java:148–178 and SloppyPhraseMatcher.java:188–221 ↔ exec/extended.rs:437–508 and sloppy_phrase.rs:911–970

**Commits** · `b1446c567`, `2c5bdad1c`

- extended.rs L437 (`crates/lucene-search/src/exec/extended.rs#L437`) · M74646

<a id="positional-sloppy_bounds"></a>
## Sloppy bounds

Java intersects postings, wraps the approximation in an impacts iterator and supplies a single dummy level at maximum integer frequency and norm one through exhaustion with no shallow work. Rust lazy phrase scorer likewise gives sloppy matching one terminal level with dummy impacts and cached maximum.

The eager multiphrase executor materializes results separately. Dummy impacts provide no finer positional block bound.

**Compared paths** · SloppyPhraseMatcher.java:83–151 ↔ exec/phrase.rs:203–250,271–302

**Commits** · `ccb9ae7c5`, `94663b11d`

- SloppyPhraseMatcher.java L83 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L83`) · M21328, M21329, M21330, M21331, M21332, M21333, M21334, M21335

<a id="positional-sloppy_reset"></a>
## Sloppy reset

The maximum frequency is a floating sum of slot frequencies, linear in slot count. Java uses a loaded flag to reuse frequencies at reset. Rust lazy scoring reads cursor frequencies before positional matching under a positive competitive threshold and initializes matcher state from position slices.

Bound checks depend on score mode. Candidate gating and actual match accumulation are distinct.

**Compared paths** · SloppyPhraseMatcher.java:153–181 ↔ exec/phrase.rs:562–590 and sloppy_phrase.rs:351–438

**Commits** · `2c5bdad1c`, `4bc4af6b8`

- SloppyPhraseMatcher.java L153 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L153`) · M21336, M21337

<a id="positional-sloppy_window"></a>
## Sloppy window

Both advance the least shifted position, maintain the largest seen and minimize the current window until crossing the next head or exhaustion. A qualifying window contributes reciprocal one-plus-distance. Rust uses i64 distances, has a two-slot loop for eligible pairs and can resume after first weight.

The algorithm follows successive minimal windows. It does not enumerate a Cartesian product of all occurrences.

**Compared paths** · SloppyPhraseMatcher.java:183–221,286–294 ↔ sloppy_phrase.rs:494–502,692–728,804–892,1048–1131

**Commits** · `074781688`, `d0853cfb8`, `4bc4af6b8`

- SloppyPhraseMatcher.java L183 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L183`) · M21338, M21339, M21345

<a id="positional-sloppy_spans"></a>
## Sloppy spans

Both preserve the lead before further advances. Start takes the minimum including current slots. End excludes the advanced lead ordinal and uses the captured occurrence. Rust tracks its occurrence index for offsets and accumulates span records.

Computing all four boundaries scans slots per emitted span. Missing Rust offset pairs default to negative one.

**Compared paths** · SloppyPhraseMatcher.java:223–283 ↔ sloppy_phrase.rs:442–453,984–1034

**Commits** · `4f0de322b`

- SloppyPhraseMatcher.java L223 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L223`) · M21340, M21341, M21342, M21343, M21344

<a id="positional-sloppy_collision"></a>
## Sloppy collision

Collisions compare raw positions within the repeat group. Both advance the lesser shifted position with offset tie break, record affected group indices, pop until marked entries are accounted for and reinsert in reverse order. Rust reuses a bool buffer and stack in scratch.

Each collision search scans up to group size. Requeue cost also depends on queue depth and number of marked indices.

**Compared paths** · SloppyPhraseMatcher.java:301–358,598–600 ↔ sloppy_phrase.rs:505–538,651–689

**Commits** · `074781688`, `2c5bdad1c`

- SloppyPhraseMatcher.java L301 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L301`) · M21346, M21347, M21348, M21358

<a id="positional-sloppy_init"></a>
## Sloppy init

Java checks repetitions once, then uses simple first positions or a repeat-aware initializer. Both pre-advance singleton group member j by j postings, or resolve colliding multi-term positions, before filling the queue. Rust keeps sorted slot indices with binary-search insertion and front removal. Java uses a heap.

Pre-advances can exhaust a group early. Rust queue movement depends on width and insertion order.

**Compared paths** · SloppyPhraseMatcher.java:379–435,449–481,501–520 and PhraseQueue.java:21–39 ↔ sloppy_phrase.rs:540–647

**Commits** · `074781688`, `2c5bdad1c`

- SloppyPhraseMatcher.java L379 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L379`) · M21349, M21350, M21351, M21352, M21353, M21354, M21355

<a id="positional-sloppy_groups"></a>
## Sloppy groups

Both ordinal terms at second sight and identify repeating slots. For singleton repeaters Java compares first-document raw positions and excludes equal offsets, then sorts groups by offset. Rust detects term groups before document traversal, with a separate explicit-position PhraseQuery helper. Flat group ranges are built by counts and prefix sums.

Group preparation differs by query entry point. Java first-document decisions are retained across subsequent candidates.

**Compared paths** · SloppyPhraseMatcher.java:526–595,603–630 ↔ sloppy_phrase.rs:94–175,213–230,367–410

**Commits** · `074781688`, `ac04e49f8`

- SloppyPhraseMatcher.java L526 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L526`) · M21356, M21357, M21359, M21360

<a id="positional-sloppy_components"></a>
## Sloppy components

For multi-term repeaters Java constructs per-slot term bitsets, repeatedly merges intersecting sets, then maps ordinals to group IDs. Rust joins repeating ordinals within each slot by path-halving union-find and assigns group IDs by root.

Storage for Java bitsets scales with repeating slots times words per repeating vocabulary. Rust uses term maps, parents and slot indices. Group enumeration order is implementation-specific.

**Compared paths** · SloppyPhraseMatcher.java:636–688 ↔ sloppy_phrase.rs:175–212,234–247

**Commits** · `074781688`

- SloppyPhraseMatcher.java L636 (`java/core/src/java/org/apache/lucene/search/SloppyPhraseMatcher.java#L636`) · M21361, M21362, M21363

