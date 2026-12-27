# Point queries and related search helpers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="opointtail-opointtail_fields"></a>
## Opointtail fields

Resolve a field number by scanning names, returning None on absence. Encode a signed long by flipping the sign bit before big-endian output so unsigned byte order preserves numeric order.

Name scan cost depends on field count. Java uses a name map. The numeric conversion is fixed width.

**Compared paths** · points_query.rs:93–114 ↔ FieldInfos.java:64–65,330–332, NumericUtils.java:200–204

**Commits** · `680a82a37`

- points_query.rs L93 (`crates/lucene-search/src/points_query.rs#L93`) · M78898, M78899

<a id="opointtail-opointtail_range"></a>
## Opointtail range

Reuse the index range resolver, mapping point errors and collecting each sorted unique live document. The shared resolver traverses BKD cells, retains live IDs and applies document ID sort and deduplication.

Low-level collector API. Java uses DocIdSetBuilder or specialized dense execution. Work depends on matching points before uniqueness.

**Compared paths** · points_query.rs:139–168, points_delete.rs:80–103 ↔ PointRangeQuery.java:134–191,302–336

**Commits** · `b180de05c`

- points_query.rs L139 (`crates/lucene-search/src/points_query.rs#L139`) · M78900

<a id="opointtail-opointtail_select"></a>
## Opointtail select

On known fields collect the BKD result and filter deletions. For pointCount equal to docCount and excess matches select the nth order statistic and sort the truncated prefix. Otherwise sort and deduplicate before truncation. Return total alongside IDs.

Selection saves sorting the tail of unique IDs. This helper assumes constant scores and materializes matches before selection.

**Compared paths** · points_query.rs:181–213 ↔ PointRangeQuery.java:252–336, TopScoreDocCollector.java:94–134

**Commits** · `7867edc49`

- points_query.rs L181 (`crates/lucene-search/src/points_query.rs#L181`) · M78901

<a id="opointtail-opointtail_merge"></a>
## Opointtail merge

Sort segments by document base and append each local prefix up to remaining room with global IDs. Add full leaf counts and stop before later leaves when n hits are held and the raw threshold is exceeded.

Requires disjoint document ranges. Uses exact counts for visited leaves and computes the relation separately. Java sets a competitive score.

**Compared paths** · points_query.rs:235–267 ↔ TopScoreDocCollectorManager.java:85–99, TopScoreDocCollector.java:94–168

**Commits** · `7867edc49`

- points_query.rs L235 (`crates/lucene-search/src/points_query.rs#L235`) · M78902

<a id="opointtail-opointtail_set_visitor"></a>
## Opointtail set visitor

Advance one sorted query cursor past keys below a cell or value. Outside prunes, a singleton equal cell permits direct ID appends, and crossing visits compare packed slices. Equality leaves the cursor in place for repeated occurrences.

Requires monotone one-dimensional visitation. Java compares bytesPerDim bytes. Rust uses supplied slices.

**Compared paths** · points_query.rs:284–330 ↔ PointInSetQuery.java:298–380

**Commits** · `eb76a889c`

- points_query.rs L284 (`crates/lucene-search/src/points_query.rs#L284`) · M78903, M78904, M78905, M78906

<a id="opointtail-opointtail_set"></a>
## Opointtail set

Ignore absent fields and empty sets. Copy, sort and deduplicate keys. Intersect once with the merge visitor for one indexed dimension or run equality boxes per key otherwise. Apply live mask, sort IDs, deduplicate and collect.

Per-call key normalization and ID storage. Java uses prefix-coded query keys and a builder.

**Compared paths** · points_query.rs:357–409 ↔ PointInSetQuery.java:94–135,204–255

**Commits** · `b6f54d6a1`, `eb76a889c`

- points_query.rs L357 (`crates/lucene-search/src/points_query.rs#L357`) · M78907

<a id="opointtail-opointtail_estimate"></a>
## Opointtail estimate

Cap at document count for full coverage, return the estimate directly for one point per document or zero matches, otherwise apply the occupancy formula in f64, truncate and floor at one.

Constant work on valid statistics. Heuristic distributional estimate, no exact-hit implication.

**Compared paths** · points_query.rs:443–465 ↔ PointValues.java:449–470

**Commits** · `eb76a889c`

- points_query.rs L443 (`crates/lucene-search/src/points_query.rs#L443`) · M78908

<a id="opointtail-opointtail_test_inputs"></a>
## Opointtail test inputs

Construct signed sortable bytes and small one- and two-dimensional BKD fixtures with indexed dimensions equal to data dimensions. One multidimensional point falls outside a test box on its second coordinate alone.

Test helpers only. No selectively indexed fixture here.

**Compared paths** · points_query/tests.rs:7–32,201–223 ↔ NumericUtils.java:200–204, PointRangeQuery.java:134–146

**Commits** · `cf85e49ba`

- tests.rs L7 (`crates/lucene-search/src/points_query/tests.rs#L7`) · M78875, M78876, M78879

<a id="opointtail-opointtail_selection_examples"></a>
## Opointtail selection examples

Compare selected prefixes and totals with full Rust ranges over single and multiple values, optional deletions, unknown fields and several limits. Compare reversed segment order and several thresholds against brute-force global IDs.

Test intent only. Inexact totals are checked against bounds, without asserting the exact Java relation.

**Compared paths** · points_query/tests.rs:39–193 ↔ PointRangeQuery.java:252–336, TopScoreDocCollector.java:94–168

**Commits** · `cf85e49ba`, `7867edc49`

- tests.rs L39 (`crates/lucene-search/src/points_query/tests.rs#L39`) · M78877, M78878

<a id="opointtail-opointtail_range_examples"></a>
## Opointtail range examples

Specify inclusive lower and upper bounds, empty and full coverage, absent fields, live masks, two independent dimensions and propagation of a point read error from altered fixture data.

Test intent only. Corruption assertion concerns a specific crossing leaf.

**Compared paths** · points_query/tests.rs:226–352 ↔ PointRangeQuery.java:134–191,252–298, PointValues.java:355–375

**Commits** · `cf85e49ba`, `b180de05c`

- tests.rs L226 (`crates/lucene-search/src/points_query/tests.rs#L226`) · M78880, M78881, M78882, M78883, M78884, M78885, M78886, M78887

<a id="opointtail-opointtail_set_examples"></a>
## Opointtail set examples

Specify discrete set membership with gaps, unsorted duplicates, absent and empty inputs, deletion masking, matching all dimensions, a short 1D input and a set covering every fixture value.

Test intent only. The short-key example covers one indexed dimension. Java validates widths during construction.

**Compared paths** · points_query/tests.rs:357–466 ↔ PointInSetQuery.java:94–128,204–255,336–380

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L357 (`crates/lucene-search/src/points_query/tests.rs#L357`) · M78888, M78889, M78890, M78891, M78892, M78893, M78894, M78895

<a id="opointtail-opointtail_cost_examples"></a>
## Opointtail cost examples

Specify the full, single-value, zero, occupancy and minimum-one estimates. Compare full and crossing boxes on a saved index, then check lead cost at and below the index estimate divided by eight and the no-estimate choice.

Test intent only. Example distinguishes point cost from actual hits.

**Compared paths** · points_query/tests.rs:474–629 ↔ PointValues.java:414–470, IndexOrDocValuesQuery.java:175–192

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L474 (`crates/lucene-search/src/points_query/tests.rs#L474`) · M78896, M78897

<a id="opointtail-opointtail_prefetch"></a>
## Opointtail prefetch

Pass the whole segment slice iterator to the shared prefetch helper. It collects terms and phrase positions through Boolean children, batches dictionary ranges then posting and position hints and returns hint errors to direct callers.

Rust page-cache and external-pager extension. One cold indicator per segment and term occurrence. Java schedules dictionary seeks during term state construction.

**Compared paths** · prefetch.rs:57–65,21–41,66–166 ↔ TermStates.java:96–122, IndexInput.java:227, PhraseQuery.java:459–478

**Commits** · `08765a319`, `8d3b4de12`

- prefetch.rs L57 (`crates/lucene-search/src/prefetch.rs#L57`) · M78910

<a id="opointtail-opointtail_profile_count"></a>
## Opointtail profile count

Increment the profile replay count once per collected doc, ignoring score, and request complete unscored collection.

Constant state. Java's count collector can also answer via a weight count or stream. This helper counts callbacks in a replay.

**Compared paths** · profile_search.rs:51–57,115–124 ↔ TotalHitCountCollector.java:37–69

**Commits** · `24f584a52`

- profile_search.rs L51 (`crates/lucene-search/src/profile_search.rs#L51`) · M78912, M78913

<a id="opointtail-opointtail_dv_check"></a>
## Opointtail dv check

Translate the six doc-value kinds to Java names. If the requested reader is missing, accept an absent field and reject an existing one with a message naming actual and one or multiple expected types.

The caller attempts allowed representations first. Name lookup depends on field metadata.

**Compared paths** · reader/doc_values.rs:28–60 ↔ DocValues.java:214–229, FieldInfos.java:330–332

**Commits** · `5c90b6bee`

- doc_values.rs L28 (`crates/lucene-search/src/reader/doc_values.rs#L28`) · M79479, M79480

<a id="opointtail-opointtail_dv_scalar"></a>
## Opointtail dv scalar

Request exactly the sorted, numeric or binary representation. Return a reader when present, otherwise check field metadata and box an empty cursor for absence.

No conversion between scalar types. Leaf errors propagate.

**Compared paths** · reader/doc_values.rs:66–77,112–140 ↔ DocValues.java:242–288

**Commits** · `5c90b6bee`, `951494268`

- doc_values.rs L66 (`crates/lucene-search/src/reader/doc_values.rs#L66`) · M79481, M79483, M79484

<a id="opointtail-opointtail_dv_plural"></a>
## Opointtail dv plural

Prefer sorted-set and sorted-numeric readers, otherwise wrap sorted or numeric values as singletons. Check both allowed types before returning empty.

At most two reader calls and one additional field check. Rust wrapper starts with no pending value.

**Compared paths** · reader/doc_values.rs:84–105,147–168 ↔ DocValues.java:301–337

**Commits** · `5c90b6bee`

- doc_values.rs L84 (`crates/lucene-search/src/reader/doc_values.rs#L84`) · M79482, M79485

<a id="opointtail-opointtail_dv_empty_moves"></a>
## Opointtail dv empty moves

A shared empty cursor starts at minus one, ends immediately on next or advance, costs zero, and records the target on advance_exact while returning false.

Constant work. No valid document value is exposed.

**Compared paths** · reader/doc_values.rs:180–205 ↔ DocValues.java:30–60,69–99,108–140

**Commits** · `5c90b6bee`

- doc_values.rs L180 (`crates/lucene-search/src/reader/doc_values.rs#L180`) · M79486, M79487, M79488, M79489, M79490

<a id="opointtail-opointtail_dv_empty_values"></a>
## Opointtail dv empty values

Empty dictionaries have zero values. Rust rejects ordinal lookups and repeated-value reads, reports zero per-doc counts, and returns sentinel ordinals, zero or empty bytes for scalar access.

No positioned value exists. Java uses singleton wrappers for plural empty readers and some assertions for undefined reads.

**Compared paths** · reader/doc_values.rs:209–261 ↔ DocValues.java:61–64,100–103,141–166, SingletonSortedSetDocValues.java:55–61

**Commits** · `5c90b6bee`, `951494268`

- doc_values.rs L209 (`crates/lucene-search/src/reader/doc_values.rs#L209`) · M79491, M79492, M79493, M79494, M79495, M79496, M79497, M79498, M79499, M79500, M79501

<a id="opointtail-opointtail_dv_singleton"></a>
## Opointtail dv singleton

Delegate doc ID, cost, next, advance and exact seek. Track whether one ordinal is available from the current sorted value. Report one value for a positioned singleton.

Constant wrapper state. Java stores the ordinal when positioned, Rust defers reading it.

**Compared paths** · reader/doc_values.rs:273–302 ↔ SingletonSortedSetDocValues.java:50–89,123–125

**Commits** · `5c90b6bee`

- doc_values.rs L273 (`crates/lucene-search/src/reader/doc_values.rs#L273`) · M79502, M79503, M79504, M79505, M79506, M79507

