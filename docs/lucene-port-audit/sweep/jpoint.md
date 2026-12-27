# Java phrase weights and point sets

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jpoint-jpoint_phrase_queue"></a>
## Jpoint phrase queue

Both order slots lexicographically by adjusted position, query offset and original ordinal. Java supplies the comparator to a bounded priority queue. Rust keeps sorted slot indices and uses partition_point then insert, with removal at zero.

Linear queue storage. Java heap updates are logarithmic while vector movement depends on rank and may be linear. The common two-pointer case is separate.

**Compared paths** · PhraseQueue.java:22–39 ↔ sloppy_phrase.rs:294–302,540–555,1038–1048

**Commits** · `074781688`

- PhraseQueue.java L22 (`java/core/src/java/org/apache/lucene/search/PhraseQueue.java#L22`) · M20959, M20960

<a id="jpoint-jpoint_phrase_stats"></a>
## Jpoint phrase stats

Java obtains statistics or a dummy scorer returning one, asks the matcher for a no-offset cursor and accesses norms only for scored work. Rust chooses the phrase implementation by shape and codec. The explicit-position path builds similarity from term statistics and uses streaming cursors or an eager singleton fallback.

Work depends on term count, posting lengths and candidate positions. Rust has separate score and explain implementations.

**Compared paths** · PhraseWeight.java:39–70, PhraseQuery.java:455–550 ↔ exec/build.rs:368–387, exec/extended.rs:510–592, explain.rs:1383–1394,1470–1485

**Commits** · `b1446c567`, `ac04e49f8`

- PhraseWeight.java L39 (`java/core/src/java/org/apache/lucene/search/PhraseWeight.java#L39`) · M20971, M20972, M20973, M20974, M20975

<a id="jpoint-jpoint_phrase_explain"></a>
## Jpoint phrase explain

Java seeks the target approximation, confirms positions, sums exact or sloppy weights and explains with a default norm of one. Rust gathers term statistics and maps from live docs to positions before selecting the requested row, computing frequency and dispatching to similarity or the no-score explanation.

Distinguishes missing terms from an alignment failure. The Rust map preparation depends on leaf postings, while the target frequency calculation depends on that document.

**Compared paths** · PhraseWeight.java:72–103 ↔ index_searcher.rs:945–986, explain.rs:1282–1468, phrase_search.rs:180–236

**Commits** · `af844b272`, `a8979055d`, `3d1a25bae`

- PhraseWeight.java L72 (`java/core/src/java/org/apache/lucene/search/PhraseWeight.java#L72`) · M20976

<a id="jpoint-jpoint_phrase_matcher"></a>
## Jpoint phrase matcher

Java requests offsets, advances the approximation, primes the first match and returns it before calling nextMatch again. Rust gathers occurrences by phrase slot, sorts alternatives by position, computes exact or sloppy intervals and iterates a list. Both expose per-field factories.

Rust interval storage scales with matches in the document. Java can advance incrementally. Occurrence decoding is a separate cost.

**Compared paths** · PhraseWeight.java:105–127, MatchesUtils.java:106–130 ↔ matches.rs:134–158,291–331,801–958,1068–1088

**Commits** · `4f0de322b`, `b9f8ad9a0`

- PhraseWeight.java L105 (`java/core/src/java/org/apache/lucene/search/PhraseWeight.java#L105`) · M20977, M20978

<a id="jpoint-jpoint_phrase_bounds"></a>
## Jpoint phrase bounds

Java delegates start and end positions and offsets to the current matcher, treats a phrase as a leaf and returns its query. Rust reads four coordinates by current interval and holds the clause in an Arc. Exact spans use first and last occurrences. Sloppy spans combine captured lead and other slots.

Constant accessor work after computing the interval. Offset availability depends on indexed data.

**Compared paths** · PhraseWeight.java:129–157 ↔ matches.rs:66–74,313–349,801–821,946–957, sloppy_phrase.rs:984–1036

**Commits** · `4f0de322b`

- PhraseWeight.java L129 (`java/core/src/java/org/apache/lucene/search/PhraseWeight.java#L129`) · M20979, M20980, M20981, M20982, M20983, M20984

<a id="jpoint-jpoint_cache"></a>
## Jpoint cache

Both Java weights declare cacheability. Rust separates eligibility from policy. The shape classifier marks point sets costly and leaves phrases under ordinary policy, with additional state checks before reuse.

A cacheable clause need not be stored. No hit-rate assumptions.

**Compared paths** · PhraseWeight.java:162–165, PointInSetQuery.java:278–281 ↔ exec/cache.rs:591–623,650–696

**Commits** · `ed0f96664`, `2f9c6853d`

- PhraseWeight.java L162 (`java/core/src/java/org/apache/lucene/search/PhraseWeight.java#L162`) · M20985
- PointInSetQuery.java L278 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L278`) · M20995

<a id="jpoint-jpoint_set_pack"></a>
## Jpoint set pack

Java consumes an ordered stream, checks dimension count, width and length, drops duplicates, rejects descending input and saves prefix-coded terms, hash, RAM estimate and endpoints. Rust validates shape, sorts and deduplicates owned packed vectors. The long constructor starts from unencoded values.

Java LongPoint sorts a cloned input first. Rust storage depends on the number of distinct points and vector ownership. The generic constructors accept different input order.

**Compared paths** · PointInSetQuery.java:71–142, LongPoint.java:252–284, PrefixCodedTerms.java:60–108 ↔ extended_query.rs:1343–1406

**Commits** · `b1446c567`

- PointInSetQuery.java L71 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L71`) · M20986, M20987

<a id="jpoint-jpoint_set_visit"></a>
## Jpoint set visit

Both use the field acceptance check and leaf dispatch rather than exposing each packed value as a term.

One callback for an accepted field independent of set cardinality.

**Compared paths** · PointInSetQuery.java:144–149 ↔ query_visitor.rs:548–550

**Commits** · `30e11744e`

- PointInSetQuery.java L144 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L144`) · M20988

<a id="jpoint-jpoint_set_supply"></a>
## Jpoint set supply

Both check field presence, dimension count and width and use the first and last packed points for per-dimension rejection before constant scoring. Java compares index dimensions, Rust reads field num_dims. Empty sets lack endpoint bounds.

O(dimensions) for the metadata checks. Full execution also requires point data and the segment document limit in Rust.

**Compared paths** · PointInSetQuery.java:151–276 ↔ exec/extended.rs:216,351–360, exec/ranges.rs:1696–1785,1854–1890

**Commits** · `f670b99cf`, `d8347d3d8`, `1ed26e29b`

- PointInSetQuery.java L151 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L151`) · M20989, M20990

<a id="jpoint-jpoint_set_merge_build"></a>
## Jpoint set merge build

The one-dimensional case intersects once. Java primes an unsigned comparator and packed term iterator, and caches an optional estimateDocCount on first demand. Rust uses a slice with a monotone index and builds integer keys for four- and eight-byte widths. The supplier probe can return presence without a numeric cost.

Integer key preparation visits the set per eligible leaf. Byte widths outside the specialization use slice comparisons.

**Compared paths** · PointInSetQuery.java:210–231,298–305 ↔ exec/extended.rs:351–360, exec/ranges.rs:1869–1879,1892–1926

**Commits** · `faebd37bb`, `e6d623afb`, `1ed26e29b`

- PointInSetQuery.java L210 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L210`) · M20991, M20992, M20996

<a id="jpoint-jpoint_set_merge_add"></a>
## Jpoint set merge add

Java grows a bulk adder and accepts individual docs or iterators directly for contained cells, otherwise checking the shared value first. Rust reserves ID space, pushes one or extends a slice, and can match a byte suffix run via a 256-bit mask.

ID work depends on emitted points before deduplication. Bulk run membership depends on prefix shape.

**Compared paths** · PointInSetQuery.java:307–334 ↔ exec/ranges.rs:2002–2070

**Commits** · `faebd37bb`, `e33fb6064`

- PointInSetQuery.java L307 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L307`) · M20997, M20998, M20999, M21000, M21001

<a id="jpoint-jpoint_set_merge_cmp"></a>
## Jpoint set merge cmp

Advance query keys below the current value or cell minimum. Equal values remain available for repeated matches. Exhaustion or a key beyond maximum rejects a cell. A collapsed equal range is wholly inside, otherwise the cell crosses.

Amortized ordered advancement with one forward cursor. The integer and unsigned byte branches assume sorted point traversal.

**Compared paths** · PointInSetQuery.java:336–381 ↔ exec/ranges.rs:1928–2000

**Commits** · `faebd37bb`, `e6d623afb`

- PointInSetQuery.java L336 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L336`) · M21002, M21003

<a id="jpoint-jpoint_set_multi_build"></a>
## Jpoint set multi build

For multiple dimensions Java reuses a visitor, copies each target into pointBytes and intersects separately, summing per-point estimates lazily on demand. Rust calls range_query with both ends equal to each target and concatenates the results.

One tree walk per distinct target. Query cost depends on how many cells each touches. The Rust call here starts actual intersections without summing estimates.

**Compared paths** · PointInSetQuery.java:243–273,395–405 ↔ exec/ranges.rs:1880–1889, lucene-codecs/src/points.rs:1015–1022,1048–1099

**Commits** · `faebd37bb`, `eb76a889c`, `ed0f96664`

- PointInSetQuery.java L243 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L243`) · M20993, M20994, M21004, M21005

<a id="jpoint-jpoint_set_multi_add"></a>
## Jpoint set multi add

Java grows the builder and adds contained IDs individually or by iterator. Values from crossing cells require packed equality. Rust uses the inclusive singleton box predicate and reserves then appends documents in the range visitor.

For ordinary equal index and data dimensions, comparing all singleton coordinates tests packed equality. Internal storage is distinct from the final doc set.

**Compared paths** · PointInSetQuery.java:407–438 ↔ lucene-codecs/src/points.rs:2030–2095, exec/ranges.rs:1881–1889

**Commits** · `ed0f96664`, `faebd37bb`

- PointInSetQuery.java L407 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L407`) · M21006, M21007, M21008, M21009, M21010

<a id="jpoint-jpoint_set_multi_cmp"></a>
## Jpoint set multi cmp

Per dimension, reject when cell minimum exceeds the selected coordinate or maximum is below it. A fully collapsed matching cell is inside. Remaining overlaps require point checks.

Worst-case linear in indexed dimensions times byte width per comparison. An early mismatch stops immediately.

**Compared paths** · PointInSetQuery.java:440–471 ↔ lucene-codecs/src/points.rs:2008–2030

**Commits** · `ed0f96664`

- PointInSetQuery.java L440 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L440`) · M21011

<a id="jpoint-jpoint_set_readback"></a>
## Jpoint set readback

Java exposes a collection view with stored cardinality. An iterator tracks its index, checks exhaustion, throws beyond end and deep-copies each prefix-decoded value. Rust exposes the sorted Vec, whose length and borrowed iterator give direct access and whose elements can be cloned explicitly.

Constant length lookup. Owned point copies cost packed width. Rust iterator exhaustion is represented by None.

**Compared paths** · PointInSetQuery.java:474–508 ↔ extended_query.rs:1343–1390

**Commits** · `b1446c567`

- PointInSetQuery.java L474 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L474`) · M21012, M21013, M21014, M21015, M21016

