# Postings encoding, clustering and regexp cache fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs64-pc64_headers"></a>
## Pc64 headers

Start terms, terms index and metadata headers with segment identity and suffix, then place the postings header and block size in terms metadata.

Alternative Zstd identifiers opt into a Rust extension.

**Compared paths** · postings_writer.rs:1279–1318,1540–1553 ↔ Lucene103BlockTreeTermsWriter.java:295–335 and Lucene104PostingsWriter.java:224–230

**Commits** · `359f5273c`, `0423a08bf`, `47281911b`

- postings_writer.rs L1279 (`crates/lucene-codecs/src/postings_writer.rs#L1279`) · M55258, M55263

<a id="pcodecs64-pc64_tree"></a>
## Pc64 tree

Feed a sorted field slice into block writing, encode metadata by index, then scan for aggregate counts. Optional training attaches a dictionary only when it can be prepared and used.

Extra O(terms) passes and Zstd training affect writes. Java accumulates statistics as terms arrive. See EX566.

**Compared paths** · postings_writer.rs:1322–1397 ↔ Lucene103BlockTreeTermsWriter.java:981–1009,1060–1094

**Commits** · `359f5273c`, `0423a08bf`, `930731c0f`

- postings_writer.rs L1322 (`crates/lucene-codecs/src/postings_writer.rs#L1322`) · M55259

<a id="pcodecs64-pc64_field_records"></a>
## Pc64 field records

Save per-field frequencies, document count, bounds and trie metadata. Prefix the records by field count and record lengths of the two footered files before closing metadata.

Rust trusts supplied document counts. Java counts set bits. Space includes buffered records and any extension dictionaries.

**Compared paths** · postings_writer.rs:1400–1444 ↔ Lucene103BlockTreeTermsWriter.java:1081–1094,1136–1145

**Commits** · `359f5273c`, `930731c0f`, `0423a08bf`

- postings_writer.rs L1400 (`crates/lucene-codecs/src/postings_writer.rs#L1400`) · M55260, M55261

<a id="pcodecs64-pc64_rewrap"></a>
## Pc64 rewrap

Foreign dictionary conversion excludes empty fields and checks sorted keys. It collects term stats, singleton IDs and four pointer or offset vectors before native encoding.

Rust adapter only. O(field terms) even for document-only fields. See EX568.

**Compared paths** · postings_writer.rs:1479–1535 ↔ Lucene103BlockTreeTermsWriter.java:981–1009

**Commits** · `359f5273c`, `9db34fc12`

- postings_writer.rs L1479 (`crates/lucene-codecs/src/postings_writer.rs#L1479`) · M55262

<a id="pcodecs64-pc64_states"></a>
## Pc64 states

Borrowed constant-time access to term bytes and field frequencies. Document-only total term frequency is exposed as minus one.

Caller supplies an in-range ordinal. No key copying by these getters.

**Compared paths** · postings_writer.rs:1592–1620 ↔ PushPostingsWriterBase.java:115–173 and Lucene104PostingsWriter.java:565–591

**Commits** · `47281911b`

- postings_writer.rs L1592 (`crates/lucene-codecs/src/postings_writer.rs#L1592`) · M55264, M55265, M55266, M55267, M55268

<a id="pcodecs64-pc64_term_metadata"></a>
## Pc64 term metadata

Export or encode pointer columns. Within one block reset bases, delta-code pointers and zigzag successive singletons at equal document pointers. Include the last position offset above 256 occurrences.

Single-item encoding starts absolute. Multi-item deltas assume dictionary order and aligned columns.

**Compared paths** · postings_writer.rs:1628–1666,3198–3280 ↔ Lucene104PostingsWriter.java:565–591,660–698

**Commits** · `47281911b`, `154b220e1`, `a118be3d6`, `de8c5d718`

- postings_writer.rs L1628 (`crates/lucene-codecs/src/postings_writer.rs#L1628`) · M55269, M55270, M55271, M55296

<a id="pcodecs64-pc64_dispatch"></a>
## Pc64 dispatch

Prevalidate all input fields, infer optional streams unless overridden and run one dictionary callback per validated field.

O(all terms) stats retained before any callback. Java streams postings per term. Override consistency remains a caller concern.

**Compared paths** · postings_writer.rs:1680–1747 ↔ PushPostingsWriterBase.java:115–165 and Lucene104PostingsWriter.java:145–211

**Commits** · `47281911b`, `f15b8987f`, `ac04e49f8`

- postings_writer.rs L1680 (`crates/lucene-codecs/src/postings_writer.rs#L1680`) · M55272, M55273

<a id="pcodecs64-pc64_columns"></a>
## Pc64 columns

Validate per field or accept precomputed statistics. Clear reusable state columns, encode terms and lend completed columns to the dictionary callback.

Amortized reuse keeps the largest field capacities. A callback error propagates after encoding.

**Compared paths** · postings_writer.rs:1762–1767,1866–1913 ↔ Lucene103BlockTreeTermsWriter.java:981–1009 and Lucene104PostingsWriter.java:565–591

**Commits** · `ac04e49f8`, `9db34fc12`

- postings_writer.rs L1762 (`crates/lucene-codecs/src/postings_writer.rs#L1762`) · M55274, M55277, M55278

<a id="pcodecs64-pc64_spill"></a>
## Pc64 spill

Attach file outputs and account for bytes already sent. Check combined lengths between batches, send all active buffers and retain capacity.

Merge path saves complete output retention. Large individual terms can exceed the threshold.

**Compared paths** · postings_writer.rs:1808–1819,2095–2125 ↔ Lucene104PostingsWriter.java:344–357,532–539

**Commits** · `90780484f`

- postings_writer.rs L1808 (`crates/lucene-codecs/src/postings_writer.rs#L1808`) · M55275, M55280, M55281

<a id="pcodecs64-pc64_stream_headers"></a>
## Pc64 stream headers

Write mandatory document and optional position and payload file headers and initialize maxima and reusable state.

Selection depends on segment-wide capabilities, including offsets without payloads.

**Compared paths** · postings_writer.rs:1825–1863 ↔ Lucene104PostingsWriter.java:145–211

**Commits** · `ac04e49f8`, `cfeb0aa99`, `9db34fc12`

- postings_writer.rs L1825 (`crates/lucene-codecs/src/postings_writer.rs#L1825`) · M55276

<a id="pcodecs64-pc64_encode"></a>
## Pc64 encode

Encode position layouts before documents. Sample absolute file pointers including spilled bytes, pulse singletons, then partition other terms into 8192-document spans, 256-document blocks and a tail.

Java interleaves the streams. Rust retains layouts per positional batch. Wide norm lookup and malformed options are separate W0269 concerns.

**Compared paths** · postings_writer.rs:1918–2087 ↔ Lucene104PostingsWriter.java:242–363,393–497,565–607

**Commits** · `9db34fc12`, `690b512c4`, `eb76a889c`, `90780484f`

- postings_writer.rs L1918 (`crates/lucene-codecs/src/postings_writer.rs#L1918`) · M55279

<a id="pcodecs64-pc64_finish"></a>
## Pc64 finish

On streamed output drain buffers and close files after footers. Otherwise append footers in memory. Serialize maxima and stream lengths into metadata.

Streamed payload capacity is released during finish. Early close failure affects later output finalization.

**Compared paths** · postings_writer.rs:2131–2202 ↔ Lucene104PostingsWriter.java:700–738

**Commits** · `90780484f`, `ac04e49f8`

- postings_writer.rs L2131 (`crates/lucene-codecs/src/postings_writer.rs#L2131`) · M55282

<a id="pcodecs64-pc64_fieldstats"></a>
## Pc64 fieldstats

Use inline term and singleton storage for a one-term field or preallocate two vectors for many. Expose the two representations as slices.

Saves tiny allocations on narrow fields. Multi-term storage still scales with all field terms.

**Compared paths** · postings_writer.rs:2399–2448 ↔ Lucene103BlockTreeTermsWriter.java:981–1009

**Commits** · `ac04e49f8`

- postings_writer.rs L2399 (`crates/lucene-codecs/src/postings_writer.rs#L2399`) · M55284, M55285, M55286

<a id="pcodecs64-pc64_short_codes"></a>
## Pc64 short codes

Emit a little-endian short carrying the low fifteen bits and a continuation flag before any higher variable-length parts.

Constant bounded work for valid nonnegative deltas and lengths.

**Compared paths** · postings_writer.rs:2455–2474 ↔ Lucene104PostingsWriter.java:374–390

**Commits** · `3514640d9`

- postings_writer.rs L2455 (`crates/lucene-codecs/src/postings_writer.rs#L2455`) · M55287, M55288

<a id="pcodecs64-pc64_impact_max"></a>
## Pc64 impact max

Track largest frontier count and serialized impact length independently at both levels for reader allocation.

Four scalar maxima do not enforce the level-one short limit.

**Compared paths** · postings_writer.rs:2491–2499 ↔ Lucene104PostingsWriter.java:401–411,504–513,716–720

**Commits** · `a48d6037c`

- postings_writer.rs L2491 (`crates/lucene-codecs/src/postings_writer.rs#L2491`) · M55289, M55290

<a id="pcodecs64-pc64_full_block"></a>
## Pc64 full block

Compute the competitive frequency and norm frontier, include skip pointers when enabled and prefix the encoded block by its boundary and length. Reuse block scratch and fold frontiers into a span.

Dominated pairs never become competitive in a union. Worst-case frontiers still retain all competitive pairs.

**Compared paths** · postings_writer.rs:2566–2663 ↔ Lucene104PostingsWriter.java:393–425,461–490

**Commits** · `83d4d9810`, `7b249a977`, `c3a675c0d`

- postings_writer.rs L2566 (`crates/lucene-codecs/src/postings_writer.rs#L2566`) · M55291

<a id="pcodecs64-pc64_doc_encoding"></a>
## Pc64 doc encoding

Maximum positive delta gives the same width as Java bitwise OR. Emit zero for consecutive IDs, packed deltas when 256 times the next width capped at 32 fits the raw range, otherwise unary bits. Pack frequencies separately.

The density threshold affects later next, advance and bitset paths. Comparison covers branch selection, not measured speed.

**Compared paths** · postings_writer.rs:2674–2786 ↔ Lucene104PostingsWriter.java:426–469

**Commits** · `3514640d9`, `fae2fbf92`, `eb76a889c`

- postings_writer.rs L2674 (`crates/lucene-codecs/src/postings_writer.rs#L2674`) · M55292

<a id="pcodecs64-pc64_level_one"></a>
## Pc64 level one

Accumulate 32 full blocks, serialize the span frontier and optional pointer data, prefix the span with end delta and measured lengths then append buffered blocks.

Three fresh byte vectors on frequency fields. Extreme frontier lengths and signed shorts are covered separately.

**Compared paths** · postings_writer.rs:2818–2901 ↔ Lucene104PostingsWriter.java:501–540

**Commits** · `8143e018e`, `c3a675c0d`, `a48d6037c`

- postings_writer.rs L2818 (`crates/lucene-codecs/src/postings_writer.rs#L2818`) · M55293

<a id="pcodecs64-pc64_tail"></a>
## Pc64 tail

Encode residual document deltas as grouped integers with an optional frequency-one bit, then write remaining frequencies as vInts.

At most 255 entries at once. Fresh scratch repeats with term count.

**Compared paths** · postings_writer.rs:2910–2936 ↔ Lucene104PostingsWriter.java:392–399 and PostingsUtil.java:55–72

**Commits** · `44b4b0165`, `3514640d9`

- postings_writer.rs L2910 (`crates/lucene-codecs/src/postings_writer.rs#L2910`) · M55294

<a id="pcodecs64-pc64_sources"></a>
## Pc64 sources

Return size, dimension and an ordinal slice. Memory-backed vectors lend the row. On-disk values decode into caller scratch and convert oversized ordinals to errors.

The constructor trusts row dimensions. Reused scratch avoids one allocation per vector read.

**Compared paths** · quantization/mod.rs:36–98 ↔ FloatVectorValues.java:36–41,107–126

**Commits** · `10ac9f571`

- mod.rs L36 (`crates/lucene-codecs/src/quantization/mod.rs#L36`) · M55297, M55298, M55299, M55300, M55301, M55302, M55303, M55304, M55305, M55306

<a id="pcodecs64-pc64_cluster"></a>
## Pc64 cluster

Defaults select PlusPlus, five restarts, ten iterations and 100000 samples. Both check empty input first, clamp k, optionally sample and run a final compensated update when labels are requested.

The single-cluster shortcut initially creates zeros. Labels require O(n) additional storage. Sandbox API only.

**Compared paths** · quantization/mod.rs:154–243 ↔ KMeans.java:36–39,59–139

**Commits** · `10ac9f571`

- mod.rs L154 (`crates/lucene-codecs/src/quantization/mod.rs#L154`) · M55307, M55308, M55309

<a id="pcodecs64-pc64_restarts"></a>
## Pc64 restarts

Reuse labels across restarts, consume a shared random stream, copy selected vectors and stop if improvement is within 1e-6. Pick the lowest observed cost.

The commit mentions SplittableRandom but source uses Random. Rust explicitly errors on zero restarts here while Java leaves the best result null.

**Compared paths** · quantization/mod.rs:258–333 ↔ KMeans.java:142–185

**Commits** · `10ac9f571`

- mod.rs L258 (`crates/lucene-codecs/src/quantization/mod.rs#L258`) · M55310, M55311, M55312, M55313

<a id="pcodecs64-pc64_forgy"></a>
## Pc64 forgy

Draw unique ordinals, then copy only those vectors. Rust tracks membership by ordinal and preserves draw order. Java iterates a hash set.

Equal-distance points can change groups. Membership scales with sample count in Rust.

**Compared paths** · quantization/mod.rs:337–352 ↔ KMeans.java:192–203 and IntHashSet.java:412–428

**Commits** · `10ac9f571`

- mod.rs L337 (`crates/lucene-codecs/src/quantization/mod.rs#L337`) · M55314

<a id="pcodecs64-pc64_reservoir"></a>
## Pc64 reservoir

For each subsequent ordinal i, replace a random slot with probability k divided by i. Rust delays reading the vector until replacement, Java fetches first.

Both scan all ordinals. This initialization differs from Algorithm R in SampleReader.

**Compared paths** · quantization/mod.rs:355–369 ↔ KMeans.java:207–218

**Commits** · `10ac9f571`

- mod.rs L355 (`crates/lucene-codecs/src/quantization/mod.rs#L355`) · M55315

<a id="pcodecs64-pc64_plus"></a>
## Pc64 plus

Update minimum squared distances against the latest center, draw from a double cumulative sum and skip zero distances. O(sample count × centers × dimensions) and linear distance storage.

A degenerate sample with no positive distance returns an explicit Rust error where Java attempts ordinal minus one.

**Compared paths** · quantization/mod.rs:372–412 ↔ KMeans.java:222–261

**Commits** · `10ac9f571`

- mod.rs L372 (`crates/lucene-codecs/src/quantization/mod.rs#L372`) · M55316

<a id="pcodecs64-pc64_lloyd"></a>
## Pc64 lloyd

Choose nearest by strict comparison, accumulate counts and component sums, replace nonempty means and optionally normalize. Use Kahan summation on the final pass.

O(n × centers × dimensions) for multiple centers. Labels precede the last mean update. Floating point reductions can differ.

**Compared paths** · quantization/mod.rs:423–496 ↔ KMeans.java:276–341

**Commits** · `10ac9f571`

- mod.rs L423 (`crates/lucene-codecs/src/quantization/mod.rs#L423`) · M55317

<a id="pcodecs64-pc64_unassigned"></a>
## Pc64 unassigned

Scan all vector and assigned-center pairs into a bounded NeighborQueue of farthest pairs. Copy popped vectors into unassigned centers.

Queue size equals empty centers. Both can retain one vector several times. Building the assigned list also scans the unassigned list for each center.

**Compared paths** · quantization/mod.rs:503–529 ↔ KMeans.java:348–371

**Commits** · `10ac9f571`

- mod.rs L503 (`crates/lucene-codecs/src/quantization/mod.rs#L503`) · M55318

<a id="pcodecs64-pc64_sample_view"></a>
## Pc64 sample view

Map ordinals through a sampled array to the source and forward the dimension. Check signed integer bounds for Java-compatible sampling.

The source interface omits unsupported Java operations. origin_ord uses direct indexing, vector_value checks bounds.

**Compared paths** · quantization/sample_reader.rs:29–59 ↔ SampleReader.java:34–82

**Commits** · `10ac9f571`

- sample_reader.rs L29 (`crates/lucene-codecs/src/quantization/sample_reader.rs#L29`) · M55319, M55320, M55321, M55322, M55323, M55324

<a id="pcodecs64-pc64_sample_draw"></a>
## Pc64 sample draw

Implement Algorithm R by drawing in zero through i inclusive. For oversized k the ordinal version preserves Java out-of-domain ordinals and the array version copies all input.

O(n) sampling, O(k) storage for valid k. The array result owns its bytes even on the all-elements path.

**Compared paths** · quantization/sample_reader.rs:70–107 ↔ SampleReader.java:93–131

**Commits** · `10ac9f571`

- sample_reader.rs L70 (`crates/lucene-codecs/src/quantization/sample_reader.rs#L70`) · M55325, M55326

<a id="pcodecs64-pc64_vector_tests"></a>
## Pc64 vector tests

Compare two Rust PlusPlus runs on 600 deterministic five-dimensional vectors through flat and memory adapters. Check invalid ordinals, scratch length and sample mapping.

A shared algorithm error can pass both. No default subsampling here. Separate Java fixture coverage lives in tests/sandbox_kmeans_fixtures.rs.

**Compared paths** · quantization/tests.rs:10–71 ↔ FloatVectorValues.java:36–41 and KMeans.java:119–139

**Commits** · `10ac9f571`

- tests.rs L10 (`crates/lucene-codecs/src/quantization/tests.rs#L10`) · M55327, M55328, M55329, M55330

<a id="pcodecs64-pc64_cluster_tests"></a>
## Pc64 cluster tests

Exercise oversized and ordinary reservoirs, illegal cluster parameters, repeated and NaN points, defaults and normalization of zero, unit and nonunit means.

Range and length assertions do not establish uniform sampling. Normalization checks use assignment enabled.

**Compared paths** · quantization/tests.rs:74–168 ↔ SampleReader.java:93–131 and KMeans.java:104–139,323–340

**Commits** · `10ac9f571`

- tests.rs L74 (`crates/lucene-codecs/src/quantization/tests.rs#L74`) · M55331, M55332, M55333, M55334

<a id="pcodecs64-pc64_regexp_budget"></a>
## Pc64 regexp budget

Distinct patterns exercise byte and entry limits in a Rust process-wide cache. Java builds the query automaton with a determinization work limit.

The byte assertion reuses the admission estimator, which excludes two retained arrays. The entry count assertion covers a different limit.

**Compared paths** · regexp/tests.rs:10–44 and regexp.rs:295–310,519–534 ↔ RegexpQuery.java:166–195

**Commits** · `03b6c7c59`, `886b61bd4`, `e95499632`

- tests.rs L10 (`crates/lucene-codecs/src/regexp/tests.rs#L10`) · M55335, M55336

<a id="pcodecs64-pc64_regexp_literal"></a>
## Pc64 regexp literal

Helpers parse to match bytes or extract an error. The literal fixture accepts cat and rejects extension, truncation and case change.

ASCII only. The error helper is used by other cases. This does not validate indexed term enumeration.

**Compared paths** · regexp/tests.rs:46–62 ↔ RegexpQuery.java:166–195

**Commits** · `03b6c7c59`

- tests.rs L46 (`crates/lucene-codecs/src/regexp/tests.rs#L46`) · M55337, M55338, M55339

