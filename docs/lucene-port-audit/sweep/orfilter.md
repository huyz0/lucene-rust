# Leaf and directory reader filters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="orfilter-filter_point_vector_hooks"></a>
## Filter point vector hooks

The default point, float-vector and byte-vector hooks return the original boxed accessors with the original borrow lifetime. The wrapper layer does no additional value decoding.

These hooks apply to existing fields. Search dispatch has a distinct policy.

**Compared paths** · reader/filter.rs:121–143 vs FilterLeafReader.java:352–365

**Commits** · `2066cf8ba`

- filter.rs L121 (`crates/lucene-search/src/reader/filter.rs#L121`) · M79669, M79670, M79671

<a id="orfilter-filter_visibility_hooks"></a>
## Filter visibility hooks

The live-doc hook returns the incoming mask by reference. Document and term-vector hooks delegate a local ID and preserve the visitor or optional result.

Custom filters can replace the document operation. Storage decoding remains delegated.

**Compared paths** · reader/filter.rs:145–164 vs FilterLeafReader.java:341–345,381–385,399–403

**Commits** · `2066cf8ba`

- filter.rs L145 (`crates/lucene-search/src/reader/filter.rs#L145`) · M79672, M79673, M79674

<a id="orfilter-filter_policy_hooks"></a>
## Filter policy hooks

Custom filters default to independent cache eligibility. NoFilter explicitly permits inner vector traversal and cache-helper reuse, preserving the transparent wrapper case.

Permissions depend on hook implementations. Java subclasses choose their cache helpers separately.

**Compared paths** · reader/filter.rs:165–184 vs FilterLeafReader.java:37–42,367–379

**Commits** · `2066cf8ba`, `774c47c43`

- filter.rs L168 (`crates/lucene-search/src/reader/filter.rs#L168`) · M79675, M79676, M79677

<a id="orfilter-filter_leaf_new"></a>
## Filter leaf new

Move a shared reader handle and an owned filter into the wrapper. Delegate access borrows the original handle in constant time.

Rust shared ownership replaces the Java parent-registration and close sequence. Codec wrapping specializes the same type.

**Compared paths** · reader/filter.rs:187–207 vs FilterLeafReader.java:325–339,478–481, FilterCodecReader.java:59–61,133–136

**Commits** · `2066cf8ba`

- filter.rs L200 (`crates/lucene-search/src/reader/filter.rs#L200`) · M79678, M79679

<a id="orfilter-filter_leaf_count"></a>
## Filter leaf count

Maximum document count comes from the delegate. Identical masks by pointer or two absent masks reuse the inner count. A changed view derives its count from the selected mask or maximum.

Mask size and lifetime come from the custom filter. Composite readers have a separate count cache.

**Compared paths** · reader/filter.rs:211–229, reader/mod.rs:1180–1182 vs FilterLeafReader.java:37–38,387–397, FilterCodecReader.java:138–159

**Commits** · `2066cf8ba`, `2fb6707cd`

- filter.rs L211 (`crates/lucene-search/src/reader/filter.rs#L211`) · M79680, M79681

<a id="orfilter-filter_leaf_context"></a>
## Filter leaf context

A single context references the wrapper at base and ordinal zero. The reader helper is shared only when the content policy allows it.

The returned context vector is owned. The underlying helper may itself be absent.

**Compared paths** · reader/filter.rs:230–243 vs IndexReader.java:409–419, FilterLeafReader.java:40–42

**Commits** · `2066cf8ba`

- filter.rs L230 (`crates/lucene-search/src/reader/filter.rs#L230`) · M79682, M79683

<a id="orfilter-filter_leaf_knn"></a>
## Filter leaf knn

Forward field, query vector, k, acceptance mask and visit limit to the delegate when authorized. Otherwise nearest_in_leaf works through the wrapper's vector accessors.

This is a routing decision. Graph availability and timeout behavior depend on the chosen reader.

**Compared paths** · reader/filter.rs:247–261, knn_search.rs:393–480 vs FilterLeafReader.java:367–379

**Commits** · `774c47c43`

- filter.rs L247 (`crates/lucene-search/src/reader/filter.rs#L247`) · M79684

<a id="orfilter-filter_leaf_lookup"></a>
## Filter leaf lookup

Borrow field infos, let the live-doc hook select the visible mask and only pass an existing field dictionary to wrap_terms. Delegate failures propagate.

Absent dictionaries bypass the hook. No independent field-info transformation is attempted.

**Compared paths** · reader/filter.rs:263–274 vs FilterLeafReader.java:341–350,410–414

**Commits** · `2066cf8ba`

- filter.rs L263 (`crates/lucene-search/src/reader/filter.rs#L263`) · M79685, M79686, M79687

<a id="orfilter-filter_leaf_single_values"></a>
## Filter leaf single values

Numeric, binary and sorted accessors each open the requested delegate once, preserve absence and errors, then wrap a present accessor through its specific hook.

The wrapper has no per-document decoding loop. User hook work is additional.

**Compared paths** · reader/filter.rs:275–292 vs FilterLeafReader.java:424–440

**Commits** · `2066cf8ba`

- filter.rs L275 (`crates/lucene-search/src/reader/filter.rs#L275`) · M79688, M79689, M79690

<a id="orfilter-filter_leaf_multi_norms"></a>
## Filter leaf multi norms

Sorted numeric, sorted set and norm streams are individually handed to the corresponding hooks after checking availability. No values are materialized by the forwarding layer.

Whether a sorted numeric singleton remains visible is a separate hook.

**Compared paths** · reader/filter.rs:293–316 vs FilterLeafReader.java:442–452,460–464

**Commits** · `2066cf8ba`

- filter.rs L293 (`crates/lucene-search/src/reader/filter.rs#L293`) · M79691, M79692, M79693

<a id="orfilter-filter_leaf_points_vectors"></a>
## Filter leaf points vectors

Obtain existing point or vector accessors by field and dispatch separately for points, floats and bytes. Return the filter result as a present optional object on success.

Availability is determined by the inner reader. The filter controls traversal after access.

**Compared paths** · reader/filter.rs:317–334 vs FilterLeafReader.java:352–365

**Commits** · `2066cf8ba`

- filter.rs L317 (`crates/lucene-search/src/reader/filter.rs#L317`) · M79694, M79695, M79696

<a id="orfilter-filter_leaf_docs"></a>
## Filter leaf docs

Pass the inner leaf as a borrowed trait object to the document hook with its visitor or to the term-vector hook with the same local ID.

This path accepts local IDs. Global-to-leaf resolution happens before these methods.

**Compared paths** · reader/filter.rs:335–340 vs FilterLeafReader.java:381–385,399–403

**Commits** · `2066cf8ba`

- filter.rs L335 (`crates/lucene-search/src/reader/filter.rs#L335`) · M79697, M79698

<a id="orfilter-filter_leaf_identity"></a>
## Filter leaf identity

Metadata and index sort remain the inner reader's. Core cache sharing uses the same opt-in as the reader helper.

The sort slice is borrowed. Eligibility assumes unchanged content for opt-in wrappers.

**Compared paths** · reader/filter.rs:341–353 vs FilterLeafReader.java:40–42,466–470

**Commits** · `2066cf8ba`, `457465b92`

- filter.rs L341 (`crates/lucene-search/src/reader/filter.rs#L341`) · M79699, M79700, M79701

<a id="orfilter-filter_leaf_support"></a>
## Filter leaf support

Delegate skip-index access and integrity checks. For singleton visibility, feed the inner result to the filter's field-specific decision hook.

The hook must reflect any replacement of the values. Java identifies a singleton by the returned implementation.

**Compared paths** · reader/filter.rs:354–366 vs FilterLeafReader.java:454–458,472–476, DocValues.java:189–195

**Commits** · `2066cf8ba`, `281bac611`, `ac04e49f8`

- filter.rs L354 (`crates/lucene-search/src/reader/filter.rs#L354`) · M79702, M79703, M79704

<a id="orfilter-filter_dyn_borrows"></a>
## Filter dyn borrows

A declared upcast and three identity implementations expose a borrowed LeafReader for a sized reader or either dynamic reader type. They neither clone payloads nor allocate.

Rust object adaptation supports the Java inheritance role. The trait declaration itself has no body.

**Compared paths** · reader/filter.rs:371–393 vs FilterLeafReader.java:322–339, FilterCodecReader.java:51–61

**Commits** · `2066cf8ba`

- filter.rs L374 (`crates/lucene-search/src/reader/filter.rs#L374`) · M79705, M79706, M79707, M79708

<a id="orfilter-filter_directory_wrap"></a>
## Filter directory wrap

The single-leaf wrapping contract is abstract and cache sharing defaults off. Construction wraps cloned segment handles in order, propagates errors, sums wrapped maxima and creates a cache helper plus an empty live-count cell.

One wrapper call per segment. The Rust sum saturates while Java checks its composite document limit.

**Compared paths** · reader/filter.rs:399–450 vs FilterDirectoryReader.java:50–78,91–94, BaseCompositeReader.java:74–113

**Commits** · `2066cf8ba`, `2fb6707cd`

- filter.rs L403 (`crates/lucene-search/src/reader/filter.rs#L403`) · M79709, M79710, M79711

<a id="orfilter-filter_directory_access"></a>
## Filter directory access

The delegate and unwrap accessors borrow the concrete directory reader. The ordered wrapped leaves are available as a borrowed slice.

The concrete inner type makes unwrap one step. Java follows a potentially nested chain.

**Compared paths** · reader/filter.rs:452–465 vs FilterDirectoryReader.java:34–43,166–169, BaseCompositeReader.java:279–282

**Commits** · `2066cf8ba`

- filter.rs L453 (`crates/lucene-search/src/reader/filter.rs#L453`) · M79712, M79713, M79714

<a id="orfilter-filter_directory_reopen"></a>
## Filter directory reopen

An unchanged delegate yields no new reader. A changed reader is wrapped again using the same shared factory. Version reads the inner segment-infos version directly.

Compares directory-based reopen. Java offers further overloads with writer, commit or executor.

**Compared paths** · reader/filter.rs:467–482 vs FilterDirectoryReader.java:96–114,146–149

**Commits** · `2066cf8ba`

- filter.rs L472 (`crates/lucene-search/src/reader/filter.rs#L472`) · M79715, M79716

<a id="orfilter-filter_directory_counts"></a>
## Filter directory counts

Maximum is stored at construction. The first live count sums the wrapped leaves and saves the result in OnceLock, so subsequent calls only read the cached count.

First-use cost includes each wrapped leaf's live count. The view assumes immutable leaf contents.

**Compared paths** · reader/filter.rs:486–495 vs BaseCompositeReader.java:81–88,142–167

**Commits** · `2fb6707cd`

- filter.rs L486 (`crates/lucene-search/src/reader/filter.rs#L486`) · M79717, M79718

<a id="orfilter-filter_directory_leaves"></a>
## Filter directory leaves

Sequential children become borrowed SubReader entries and the depth-first walk assigns ordinals and bases. The owned-handle route clones the vector of Arcs. Both traversals are linear in leaf count.

Separate wrapped_leaves access can borrow a slice. Java caches the top-level context after initial construction.

**Compared paths** · reader/filter.rs:496–498,509–517, reader/mod.rs:1284–1304 vs CompositeReader.java:93–101, CompositeReaderContext.java:69–74,95–121, BaseCompositeReader.java:279–282

**Commits** · `2066cf8ba`

- filter.rs L496 (`crates/lucene-search/src/reader/filter.rs#L496`) · M79719, M79721, M79722

<a id="orfilter-filter_directory_cache"></a>
## Filter directory cache

When the factory authorizes sharing, return the inner cache helper. Other wrappers use their own helper, giving each view a separate key.

Rust helper cleanup follows handle lifetime. Java's DelegatingCacheHelper attaches the wrapped notification to the delegate.

**Compared paths** · reader/filter.rs:499–505 vs FilterDirectoryReader.java:171–202, ExitableDirectoryReader.java:967–969

**Commits** · `2066cf8ba`, `2fb6707cd`

- filter.rs L499 (`crates/lucene-search/src/reader/filter.rs#L499`) · M79720

<a id="orfilter-filter_terms_open"></a>
## Filter terms open

Delegate plain iteration or pass the DFA and optional starting term to the inner intersection, preserving any specialized implementation.

Java's base FilterTerms inherits generic intersection unless a subclass overrides it. Correct forwarding assumes unchanged term order.

**Compared paths** · reader/filter.rs:530–539 vs FilterLeafReader.java:90–116, Terms.java:51–87

**Commits** · `2066cf8ba`

- filter.rs L530 (`crates/lucene-search/src/reader/filter.rs#L530`) · M79723, M79724

<a id="orfilter-filter_terms_counts"></a>
## Filter terms counts

Return dictionary size, summed frequencies, summed document frequencies and document count directly from the inner terms object.

No aggregation across leaves. Retrieval costs and unknown-count conventions remain those of the delegate.

**Compared paths** · reader/filter.rs:540–551 vs FilterLeafReader.java:118–136

**Commits** · `2066cf8ba`

- filter.rs L540 (`crates/lucene-search/src/reader/filter.rs#L540`) · M79725, M79726, M79727, M79728

<a id="orfilter-filter_terms_features"></a>
## Filter terms features

Forward the four field capability queries for frequencies, offsets, positions and payloads without inspecting postings.

Capability flags come from the field implementation and do not establish presence in a given occurrence.

**Compared paths** · reader/filter.rs:552–563 vs FilterLeafReader.java:138–156

**Commits** · `2066cf8ba`

- filter.rs L552 (`crates/lucene-search/src/reader/filter.rs#L552`) · M79729, M79730, M79731, M79732

<a id="orfilter-filter_terms_extrema"></a>
## Filter terms extrema

Return the delegate's optional minimum and maximum bytes. Specialized extrema lookup stays available through the Rust wrapper.

Returned Rust bytes are owned. The default Java terms base can seek by ordinal or fall back to digit search.

**Compared paths** · reader/filter.rs:564–569 vs Terms.java:138–175

**Commits** · `2066cf8ba`

- filter.rs L564 (`crates/lucene-search/src/reader/filter.rs#L564`) · M79733, M79734

<a id="orfilter-filter_enum_movement"></a>
## Filter enum movement

Forward next, current bytes, ceiling seek and exact seek to a single shared cursor, preserving position and result status.

The wrapper borrows returned bytes and implements synchronous seeks here. Java also exposes prepareSeekExact.

**Compared paths** · reader/filter.rs:578–589 vs FilterLeafReader.java:187–195,202–210

**Commits** · `2066cf8ba`

- filter.rs L578 (`crates/lucene-search/src/reader/filter.rs#L578`) · M79735, M79736, M79737, M79738

<a id="orfilter-filter_enum_statistics"></a>
## Filter enum statistics

Document frequency and total frequency are forwarded. The flags select postings or impacts iterators supplied by the inner cursor.

Rust returns boxed iterators. Java's postings call additionally accepts an iterator for reuse.

**Compared paths** · reader/filter.rs:590–601 vs FilterLeafReader.java:217–235

**Commits** · `2066cf8ba`

- filter.rs L590 (`crates/lucene-search/src/reader/filter.rs#L590`) · M79739, M79740, M79741, M79742

<a id="orfilter-filter_enum_ord_state"></a>
## Filter enum ord state

Ordinal retrieval and repositioning, state snapshot and state-based seek pass directly to the delegate, including unsupported-operation errors.

The wrapper cannot add ordinal support or make incompatible states transferable between dictionaries.

**Compared paths** · reader/filter.rs:602–613 vs FilterLeafReader.java:197–200,212–215,237–250

**Commits** · `2066cf8ba`, `d9611e379`

- filter.rs L602 (`crates/lucene-search/src/reader/filter.rs#L602`) · M79743, M79744, M79745, M79746

<a id="orfilter-filter_postings_step"></a>
## Filter postings step

Read the current document ID and advance by one posting through the original iterator. No independent document state or filtering is introduced.

Other postings methods belong to a different review batch.

**Compared paths** · reader/filter.rs:622–627 vs FilterLeafReader.java:271–274,281–284

**Commits** · `2066cf8ba`

- filter.rs L622 (`crates/lucene-search/src/reader/filter.rs#L622`) · M79747, M79748

