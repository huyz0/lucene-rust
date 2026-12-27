# BKD partition and leaf encoding

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs7-bk-hist"></a>
## Bk hist

Scan selected dimension then data and doc. Earlier mismatch resets histogram with previous count in old bucket.

Stops prefix checks at known minimum.

**Compared paths** · BKDRadixSelector.java:140–228 and lucene-codecs/src/bkd_writer.rs:1422–1501

**Commits** · `5941fe446`

- bkd_writer.rs L1422 (`crates/lucene-codecs/src/bkd_writer.rs#L1422`) · M50841, M50842

<a id="pcodecs7-bk-divide"></a>
## Bk divide

Split equal records by quota. Otherwise route outer buckets directly and recurse on median bucket offline unless it fits heap.

Final byte ties split by count. See EX538.

**Compared paths** · BKDRadixSelector.java:254–375 and lucene-codecs/src/bkd_writer.rs:1506–1679

**Commits** · `5941fe446`

- bkd_writer.rs L1506 (`crates/lucene-codecs/src/bkd_writer.rs#L1506`) · M50843, M50844

<a id="pcodecs7-bk-target"></a>
## Bk target

Swap whole records. Compare selected suffix then data dimensions then doc bytes. Pivot snapshots value and doc.

Subtraction assumes legal nonnegative docs.

**Compared paths** · MutablePointTreeReaderUtils.java:133–260 and lucene-codecs/src/bkd_writer.rs:1696–1760,1825–1828

**Commits** · `5941fe446`

- bkd_writer.rs L1696 (`crates/lucene-codecs/src/bkd_writer.rs#L1696`) · M50845, M50846, M50847, M50848, M50849, M50854

<a id="pcodecs7-bk-intro"></a>
## Bk intro

Big endian u128 comparison preserves unsigned dimension order then data and doc. Specialized 4 and 8 byte loads.

Widths through 16 bytes.

**Compared paths** · MutablePointTreeReaderUtils.java:88–139 and lucene-codecs/src/bkd_writer.rs:1782–1821

**Commits** · `5941fe446`

- bkd_writer.rs L1782 (`crates/lucene-codecs/src/bkd_writer.rs#L1782`) · M50850, M50851, M50852, M50853

<a id="pcodecs7-bk-order"></a>
## Bk order

Check stride and order 1D keys with doc tie break. General path orders indices by bytes and doc.

Key materialization scales with points.

**Compared paths** · MutablePointTreeReaderUtils.java:41–85 and lucene-codecs/src/bkd_writer.rs:1834–1896

**Commits** · `5941fe446`

- bkd_writer.rs L1834 (`crates/lucene-codecs/src/bkd_writer.rs#L1834`) · M50855, M50856

<a id="pcodecs7-bk-field"></a>
## Bk field

Reject mixed or finished writes. Empty produces no plan. Track indexed bounds and distinct docs and allocate leaf offsets and splits.

Indexed dimensions determine bounds size.

**Compared paths** · BKDWriter.java:455–614 and lucene-codecs/src/bkd_writer.rs:1901–1955,2260–2286

**Commits** · `5941fe446`

- bkd_writer.rs L1901 (`crates/lucene-codecs/src/bkd_writer.rs#L1901`) · M50857, M50862

<a id="pcodecs7-bk-build"></a>
## Bk build

Choose leaf sort dimension by suffix byte cardinality and count adjacent distinct values after sorting. Interior partitions by balanced leaf count and restores parent counters.

Exact bounds refreshed every four levels above two indexed dimensions.

**Compared paths** · BKDWriter.java:1650–1855 and lucene-codecs/src/bkd_writer.rs:1960–2169

**Commits** · `5941fe446`

- bkd_writer.rs L1960 (`crates/lucene-codecs/src/bkd_writer.rs#L1960`) · M50858, M50859

<a id="pcodecs7-bk-merge"></a>
## Bk merge

Heapify nonempty heads by value and doc and sift after replacing or removing root. O(k) heads and O(N log k) work.

Inputs already mapped and filtered.

**Compared paths** · BKDWriter.java:645–714 and lucene-codecs/src/bkd_writer.rs:2179–2231

**Commits** · `5941fe446`

- bkd_writer.rs L2179 (`crates/lucene-codecs/src/bkd_writer.rs#L2179`) · M50860

<a id="pcodecs7-bk-meta"></a>
## Bk meta

Write versioned dimensions, leaf counts, bounds, point and distinct doc counts, index length and pointers in sequence.

Layout comparison only.

**Compared paths** · BKDWriter.java:1260–1317 and lucene-codecs/src/bkd_writer.rs:2237–2254

**Commits** · `5941fe446`

- bkd_writer.rs L2237 (`crates/lucene-codecs/src/bkd_writer.rs#L2237`) · M50861

<a id="pcodecs7-bk-stream"></a>
## Bk stream

Single indexed dimension accumulates adjacent distinct counts, flushes full and final leaves and records boundary values and offsets.

First and last assume sorted input. Empty yields no plan.

**Compared paths** · BKDWriter.java:700–875 and lucene-codecs/src/bkd_writer.rs:2301–2419

**Commits** · `5941fe446`

- bkd_writer.rs L2301 (`crates/lucene-codecs/src/bkd_writer.rs#L2301`) · M50863, M50864, M50865, M50866

<a id="pcodecs7-bk-runs"></a>
## Bk runs

Emit docs and prefixes. Constant marker ff, low cost ties favor fe full value runs, otherwise suffix byte runs capped at 255.

Suffix bounds for multiple indexed dimensions.

**Compared paths** · BKDWriter.java:1332–1499 and lucene-codecs/src/bkd_writer.rs:2428–2559

**Commits** · `5941fe446`

- bkd_writer.rs L2428 (`crates/lucene-codecs/src/bkd_writer.rs#L2428`) · M50867, M50868

<a id="pcodecs7-bk-pack"></a>
## Bk pack

Omit left leaf pointers and singleton left lengths. Encode direction dependent prefix delta and restore suffix and direction after recursion.

Concatenate buffered blocks.

**Compared paths** · BKDWriter.java:1077–1260 and lucene-codecs/src/bkd_writer.rs:2566–2687

**Commits** · `5941fe446`

- bkd_writer.rs L2566 (`crates/lucene-codecs/src/bkd_writer.rs#L2566`) · M50869, M50870

<a id="pcodecs7-bk-doc-test"></a>
## Bk doc test

Round trips cover dense, continuous, singleton, repeated and 16/21/24/32 bit cases. Legacy 24 bit check decodes eight IDs from three words then tail.

Fixtures inspected only.

**Compared paths** · DocIdsWriter.java:40–210 and lucene-codecs/src/bkd_writer.rs:2695–2764

**Commits** · `5941fe446`

- bkd_writer.rs L2695 (`crates/lucene-codecs/src/bkd_writer.rs#L2695`) · M50871, M50872, M50873

<a id="pcodecs7-bk-invalid-test"></a>
## Bk invalid test

Guard fixtures cover dimensions, width, heap, version, repeat finish, count overrun, stride and missing temp directory.

Rust error contracts, no execution.

**Compared paths** · BKDWriter.java:455–614 and lucene-codecs/src/bkd_writer.rs:2767–2825

**Commits** · `5941fe446`

- bkd_writer.rs L2767 (`crates/lucene-codecs/src/bkd_writer.rs#L2767`) · M50874, M50875, M50876

