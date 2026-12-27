# Skip cursor and codec adapters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oslow-sk_fixture"></a>
## Sk fixture

Fixed test cursor models ten IDs, values three through four and multiplicity one. Clone copies position.

No Java clone contract.

**Compared paths** · reader/skipper/tests.rs:132–168 and DocValuesSkipper.java:43–112

**Commits** · `cf85e49ba`, `240c10cf7`

- tests.rs L132 (`crates/lucene-search/src/reader/skipper/tests.rs#L132`) · M80310, M80311, M80312, M80313, M80314, M80315, M80316, M80317, M80318, M80319

<a id="oslow-sk_dispatch"></a>
## Sk dispatch

Assertions cover overlap, exhaustion, independent clone and debug representation.

Read only. Single level.

**Compared paths** · reader/skipper/tests.rs:172–195 and DocValuesSkipper.java:118–136

**Commits** · `cf85e49ba`, `240c10cf7`

- tests.rs L172 (`crates/lucene-search/src/reader/skipper/tests.rs#L172`) · M80320

<a id="oslow-sk_interface"></a>
## Sk interface

Clone native cursors or invoke clone_box. Mirror per-level ID, value and count bounds plus global extrema, count and multiplicity.

Rust advance has no checked I/O result.

**Compared paths** · reader/skipper.rs:26–64 and DocValuesSkipper.java:40–112

**Commits** · `ac04e49f8`, `240c10cf7`

- skipper.rs L26 (`crates/lucene-search/src/reader/skipper.rs#L26`) · M80321, M80322, M80323, M80324, M80325, M80326, M80327, M80328, M80329, M80330, M80331, M80332, M80333

<a id="oslow-sk_wrap"></a>
## Sk wrap

Construct binary, text or external cursor. Dispatch advance and level count by variant.

Only external cursor uses boxed dynamic dispatch.

**Compared paths** · reader/skipper.rs:94–125 and DocValuesSkipper.java:40–43

**Commits** · `ac04e49f8`, `240c10cf7`

- skipper.rs L94 (`crates/lucene-search/src/reader/skipper.rs#L94`) · M80334, M80335, M80336, M80337, M80338

<a id="oslow-sk_range"></a>
## Sk range

Initialize at zero, climb through disjoint parents and advance after highest disjoint interval. Inclusive endpoints match.

Saturating increments agree for legal IDs.

**Compared paths** · reader/skipper.rs:184–201 and DocValuesSkipper.java:118–136

**Commits** · `ac04e49f8`, `240c10cf7`

- skipper.rs L184 (`crates/lucene-search/src/reader/skipper.rs#L184`) · M80339

<a id="oslow-slow_single"></a>
## Slow single

Allocate wrapper for erased leaf, delegate counts and helper, expose one context.

Java detects existing codec and checks noncodec integrity.

**Compared paths** · reader/slow_codec.rs:45–66 and SlowCodecReaderWrapper.java:53–60,112–143

**Commits** · `2066cf8ba`

- slow_codec.rs L45 (`crates/lucene-search/src/reader/slow_codec.rs#L45`) · M80340, M80341, M80342, M80343, M80344

<a id="oslow-slow_forward"></a>
## Slow forward

Forward bounded search, fields, masks, dictionaries, points and both vector types.

Reader selects graph or scan.

**Compared paths** · reader/slow_codec.rs:70–90,115–123 and SlowCodecReaderWrapper.java:112–114,153–198,375–404

**Commits** · `2066cf8ba`, `774c47c43`

- slow_codec.rs L70 (`crates/lucene-search/src/reader/slow_codec.rs#L70`) · M80345, M80346, M80347, M80348, M80355, M80356, M80357

<a id="oslow-slow_columns"></a>
## Slow columns

Delegate five column streams, norms, skip access and singleton detection.

No column materialization by adapter.

**Compared paths** · reader/slow_codec.rs:91–114,139–147 and SlowCodecReaderWrapper.java:267–337

**Commits** · `2066cf8ba`, `ac04e49f8`, `281bac611`

- slow_codec.rs L91 (`crates/lucene-search/src/reader/slow_codec.rs#L91`) · M80349, M80350, M80351, M80352, M80353, M80354, M80363, M80364

<a id="oslow-slow_io"></a>
## Slow io

Forward stored visitors, term vectors, metadata, sort, core identity and explicit check.

Integrity timing differs.

**Compared paths** · reader/slow_codec.rs:124–150 and SlowCodecReaderWrapper.java:127–144,200–261,340–370

**Commits** · `2066cf8ba`, `457465b92`

- slow_codec.rs L124 (`crates/lucene-search/src/reader/slow_codec.rs#L124`) · M80358, M80359, M80360, M80361, M80362, M80365

<a id="oslow-slow_join"></a>
## Slow join

Reject empty, unwrap singleton. Otherwise validate creation majors, collect starts and merged metadata and join visibility.

Dense global mask replaces segmented view.

**Compared paths** · reader/slow_codec.rs:173–221 and SlowCompositeCodecReaderWrapper.java:50–99

**Commits** · `2066cf8ba`, `457465b92`

- slow_codec.rs L173 (`crates/lucene-search/src/reader/slow_codec.rs#L173`) · M80366, M80367

<a id="oslow-slow_location"></a>
## Slow location

Partition checked IDs at last eligible start. Delegate counts and return one uncached leaf.

Equal bases skip empty children.

**Compared paths** · reader/slow_codec.rs:224–255 and SlowCompositeCodecReaderWrapper.java:101–120,1057–1099

**Commits** · `2066cf8ba`

- slow_codec.rs L224 (`crates/lucene-search/src/reader/slow_codec.rs#L224`) · M80368, M80369, M80370, M80371, M80372

<a id="oslow-slow_access"></a>
## Slow access

Reject direct vector search. Expose merged fields, visibility and dictionaries with shifted bases.

Vector retrieval remains separate.

**Compared paths** · reader/slow_codec.rs:259–288 and SlowCompositeCodecReaderWrapper.java:500–575,1042–1075

**Commits** · `2066cf8ba`, `774c47c43`

- slow_codec.rs L259 (`crates/lucene-search/src/reader/slow_codec.rs#L259`) · M80373, M80374, M80375, M80376

<a id="oslow-slow_values"></a>
## Slow values

Delegate to multi-reader views. Sorted variants construct maps on each direct call in both implementations.

Java can reuse maps inside a retained producer. Direct getters create new producers.

**Compared paths** · reader/slow_codec.rs:289–312 and SlowCompositeCodecReaderWrapper.java:292,377–386,413–487 and CodecReader.java:170–198

**Commits** · `2066cf8ba`

- slow_codec.rs L289 (`crates/lucene-search/src/reader/slow_codec.rs#L289`) · M80377, M80378, M80379, M80380, M80381, M80382

<a id="oslow-slow_spatial"></a>
## Slow spatial

Filter point access by dimensions and collect present float or byte vectors with original bases.

Absent leaves occupy IDs.

**Compared paths** · reader/slow_codec.rs:313–351 and SlowCompositeCodecReaderWrapper.java:597–620,837–890

**Commits** · `2066cf8ba`

- slow_codec.rs L313 (`crates/lucene-search/src/reader/slow_codec.rs#L313`) · M80383, M80384, M80385

<a id="oslow-slow_stored"></a>
## Slow stored

Locate one leaf and remap callbacks and vector fields to composite numbering.

Translation depends on field count.

**Compared paths** · reader/slow_codec.rs:352–365 and SlowCompositeCodecReaderWrapper.java:122–209,220–272

**Commits** · `2066cf8ba`

- slow_codec.rs L352 (`crates/lucene-search/src/reader/slow_codec.rs#L352`) · M80386, M80387

<a id="oslow-slow_meta"></a>
## Slow meta

Compute creation major, minimum version and block presence with no index sort.

Java saves result at construction.

**Compared paths** · reader/slow_codec.rs:366–371 and SlowCompositeCodecReaderWrapper.java:77–95,1072–1074

**Commits** · `457465b92`

- slow_codec.rs L366 (`crates/lucene-search/src/reader/slow_codec.rs#L366`) · M80388, M80389

