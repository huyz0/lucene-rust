# Composite points and reader sorting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="osort-merged_end"></a>
## Merged end

No core helper. Check constituents until failure.

Java distributes checks across components.

**Compared paths** · reader/slow_codec.rs:372–380 and SlowCompositeCodecReaderWrapper.java:148–154,1057–1059

**Commits** · `2066cf8ba`

- slow_codec.rs L372 (`crates/lucene-search/src/reader/slow_codec.rs#L372`) · M80390, M80391

<a id="osort-merged_bounds"></a>
## Merged bounds

Fold unsigned extrema per indexed dimension, use first geometry and sum counts.

Rust saves bounds. Java derives on demand.

**Compared paths** · reader/slow_codec.rs:393–445,506–528 and SlowCompositeCodecReaderWrapper.java:659–665,683–798

**Commits** · `2066cf8ba`

- slow_codec.rs L393 (`crates/lucene-search/src/reader/slow_codec.rs#L393`) · M80392, M80393, M80394, M80401, M80402, M80403, M80404, M80405, M80406, M80407

<a id="osort-merged_visit"></a>
## Merged visit

One root comparison selects rejection, shifted IDs or shifted packed values. Crossing estimates half rounded up.

Rust forwards grow where Java uses default.

**Compared paths** · reader/slow_codec.rs:456–505 and SlowCompositeCodecReaderWrapper.java:625–680 and PointValues.java:414–435

**Commits** · `2066cf8ba`, `9cadb54e4`

- slow_codec.rs L456 (`crates/lucene-search/src/reader/slow_codec.rs#L456`) · M80395, M80396, M80397, M80398, M80399, M80400

<a id="osort-sorting_map"></a>
## Sorting map

Validate inverse slots and index either direction.

Dense arrays versus packed map. Requires valid IDs.

**Compared paths** · reader/sorting.rs:61–96 and Sorter.java:55–74,260–305

**Commits** · `2066cf8ba`

- sorting.rs L61 (`crates/lucene-search/src/reader/sorting.rs#L61`) · M80408, M80409, M80410, M80411

<a id="osort-sorting_keys"></a>
## Sorting keys

Build nullable keys, select extrema or middle ordinals and rank binary bytes.

Binary implemented despite introductory comment. Sorted floating keys decoded via SortKeyComparator.

**Compared paths** · reader/sorting.rs:100–166 and SortField.java:602–630 and SortedNumericSortField.java:373–386 and SortedSetSortField.java:199–205

**Commits** · `2066cf8ba`, `f2a2bc9af`

- sorting.rs L100 (`crates/lucene-search/src/reader/sorting.rs#L100`) · M80412

<a id="osort-sorting_order"></a>
## Sorting order

Compare keys by priority then ID. Identity returns no map.

Java checks order before allocating permutation and supports parent keys.

**Compared paths** · reader/sorting.rs:173–211 and Sorter.java:132–171,185–238

**Commits** · `2066cf8ba`

- sorting.rs L173 (`crates/lucene-search/src/reader/sorting.rs#L173`) · M80413, M80414

<a id="osort-sorting_setup"></a>
## Sorting setup

Validate length, remap visibility and delegate counts. Single context without helper sharing.

Mapped mask eager. Identity reuses original.

**Compared paths** · reader/sorting.rs:217–255,269–284 and SortingCodecReader.java:398–435,525–531

**Commits** · `2066cf8ba`

- sorting.rs L217 (`crates/lucene-search/src/reader/sorting.rs#L217`) · M80415, M80416, M80418, M80419, M80420, M80421

<a id="osort-sorting_collect"></a>
## Sorting collect

Collect document and value pairs then scatter into optional slots.

Pair storage overlaps destination.

**Compared paths** · reader/sorting.rs:258–265,288–300 and SortingCodecReader.java:726–736

**Commits** · `2066cf8ba`

- sorting.rs L258 (`crates/lucene-search/src/reader/sorting.rs#L258`) · M80417, M80422

<a id="osort-sorting_knn"></a>
## Sorting knn

Reject nearest search on sorting views.

Java distinguishes whether a permutation was required.

**Compared paths** · reader/sorting.rs:303–312 and SortingCodecReader.java:403–425,585–595

**Commits** · `774c47c43`

- sorting.rs L303 (`crates/lucene-search/src/reader/sorting.rs#L303`) · M80423

<a id="osort-sorting_view"></a>
## Sorting view

Keep field table and choose original or mapped visibility and dictionaries.

Absent fields stay absent.

**Compared paths** · reader/sorting.rs:314–331 and SortingCodecReader.java:525–531 and FreqProxTermsWriter.java:143–162

**Commits** · `2066cf8ba`

- sorting.rs L314 (`crates/lucene-search/src/reader/sorting.rs#L314`) · M80424, M80425, M80426

<a id="osort-sorting_columns"></a>
## Sorting columns

Materialize numeric, binary, sorted, sorted numeric, set or norm in destination order. Retain sorted dictionaries.

Identity bypasses rebuilding. Java caches latest column.

**Compared paths** · reader/sorting.rs:332–407 and SortingCodecReader.java:622–699,797–818

**Commits** · `2066cf8ba`

- sorting.rs L332 (`crates/lucene-search/src/reader/sorting.rs#L332`) · M80427, M80428, M80429, M80430, M80431, M80432

<a id="osort-sorting_geometry"></a>
## Sorting geometry

Wrap points with ID translation. Derive sorted ordinals from mapped vector IDs for both encodings.

Identity preserves leaf objects.

**Compared paths** · reader/sorting.rs:408–440 and SortingCodecReader.java:74–128,245–355

**Commits** · `2066cf8ba`

- sorting.rs L408 (`crates/lucene-search/src/reader/sorting.rs#L408`) · M80433, M80434, M80435

<a id="osort-sorting_stored"></a>
## Sorting stored

Translate stored and term vector IDs back, replace metadata sort, disable core helper and delegate integrity.

Block flag retained.

**Compared paths** · reader/sorting.rs:441–465 and SortingCodecReader.java:398–425,700–725,783–791

**Commits** · `2066cf8ba`, `457465b92`

- sorting.rs L441 (`crates/lucene-search/src/reader/sorting.rs#L441`) · M80436, M80437, M80438, M80439, M80440, M80441

<a id="osort-sorting_dictionary"></a>
## Sorting dictionary

Wrap sequential and automaton enumerators. Preserve statistics, capabilities and extrema.

Term order unchanged.

**Compared paths** · reader/sorting.rs:481–530 and FreqProxTermsWriter.java:143–163 and FilterLeafReader.java:90–158

**Commits** · `2066cf8ba`

- sorting.rs L481 (`crates/lucene-search/src/reader/sorting.rs#L481`) · M80442, M80443, M80444, M80445, M80446, M80447, M80448, M80449, M80450, M80451, M80452, M80453

<a id="osort-sorting_seeks"></a>
## Sorting seeks

Delegate bytes, next, ceiling and exact seeks, frequencies and state restoration.

Requires compatible state.

**Compared paths** · reader/sorting.rs:542–559,603–608 and FilterLeafReader.java:161–236

**Commits** · `2066cf8ba`, `d9611e379`

- sorting.rs L542 (`crates/lucene-search/src/reader/sorting.rs#L542`) · M80454, M80455, M80456, M80457, M80458, M80459, M80462, M80463

<a id="osort-sorting_postings"></a>
## Sorting postings

Permute IDs, frequencies and positions together. Conservative impacts.

No-offset start minus one and end zero reflect Java reset.

**Compared paths** · reader/sorting.rs:562–602 and FreqProxTermsWriter.java:176–255,440–508

**Commits** · `2066cf8ba`

- sorting.rs L562 (`crates/lucene-search/src/reader/sorting.rs#L562`) · M80460, M80461

<a id="osort-sorting_array"></a>
## Sorting array

Start before first ID, scan optional slots and reset row offset on movement.

Sticky exhaustion on next. Sparse gaps walked by slot.

**Compared paths** · reader/sorting.rs:624–661 and NumericDocValuesWriter.java:242–278,318–324

**Commits** · `2066cf8ba`

- sorting.rs L624 (`crates/lucene-search/src/reader/sorting.rs#L624`) · M80464, M80465, M80466, M80467, M80468, M80469

