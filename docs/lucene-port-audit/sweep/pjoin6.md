# Parent joins and sorting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pjoin6-pjoin6_collect"></a>
## Pjoin6 collect

In a scored batch the first hit in a block selects the next parent bit and starts its aggregate. Further hits below that parent update it. Passing the parent emits it once and end-of-batch emits the final pending parent. The collector keeps one aggregate.

The overlap check is on equality with an already selected parent. Java throws there, Rust retains the first error until the child bulk call returns. None mode uses the iterator.

**Compared paths** · ToParentBlockJoinQuery.java:585–613 ↔ exec/join.rs:139–182,261–284,455–489,523–550

**Commits** · `e54b44e37`, `ea3011c85`

- ToParentBlockJoinQuery.java L585 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L585`) · M29697, M29698

<a id="pjoin6-pjoin6_rewrite"></a>
## Pjoin6 rewrite

Java asks the child to rewrite, rebuilding the parent join on an identity change. Rust walks the child during reader-dependent preparation and clones the outer query to replace a changed child, preserving producer and aggregation mode.

This is a separate preparation pass for selected query types. Ordinary structural rewrite can leave extended clauses intact. Other block-join directions use separate dispatch.

**Compared paths** · ToParentBlockJoinQuery.java:618–626 ↔ rescorer.rs:829–869,906–921,967–1004, extended_query.rs:274–280, query.rs:785–876

**Commits** · `aa6b74bca`, `e54b44e37`

- ToParentBlockJoinQuery.java L618 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L618`) · M29699

<a id="pjoin6-pjoin6_query_identity"></a>
## Pjoin6 query identity

Equality checks child, parent selector and score mode. Java uses the selector's equality and hash. Rust first checks shared producer identity then compares keys. Structural indexing hashes producer key and child and resolves candidate equality separately. Debug formatting includes the producer key and mode.

The Rust fingerprint omits mode. Equal fingerprints alone do not decide equality. A query-backed producer formats its complete debug representation to obtain a key. EX434 extension confirmed by conjunction and disjunction. Hashing 512 required joins sharing a producer with one MUST TermInSet of one million eight-byte keys formats at least 12.288 GB cumulatively before equality, given 24 formatted bytes per vector. Java TermInSetQuery:113,208–209 caches its hash. This is transient work, separate from EX258.

**Compared paths** · ToParentBlockJoinQuery.java:628–652 ↔ join/query.rs:42–90, join/mod.rs:109–134, query/partial.rs:26–30,169–172

**Commits** · `e54b44e37`, `ad27f3605`, `3f59e1f06`

- ToParentBlockJoinQuery.java L628 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java#L628`) · M29700, M29701, M29702, M29703

<a id="pjoin6-pjoin6_sort_setup"></a>
## Pjoin6 sort setup

Java convenience overloads forward to the full constructor, using the same direction twice unless separately supplied and null for unspecified missing values. Rust exposes both directions, both optional missing values and both shared filters in a single constructor.

Parent reverse controls result order. Child reverse independently selects maximum instead of minimum.

**Compared paths** · ToParentBlockJoinSortField.java:65–72,85–93,115–132,155–170 ↔ join/sort.rs:125–139,158–207

**Commits** · `e54b44e37`

- ToParentBlockJoinSortField.java L65 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinSortField.java#L65`) · M29704, M29705, M29706, M29707

<a id="pjoin6-pjoin6_validate"></a>
## Pjoin6 validate

Java checks supported sort types and validates non-null child defaults against the numeric wrapper class or the two string sentinels. Rust restricts sort type to five enum variants and checks both optional defaults against the type before storing them.

Construction only. Rust enum variants exclude arbitrary Java objects and the fields can be assigned after construction.

**Compared paths** · ToParentBlockJoinSortField.java:172–204 ↔ join/sort.rs:72–122,167–194

**Commits** · `e54b44e37`

- ToParentBlockJoinSortField.java L172 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinSortField.java#L172`) · M29708, M29709

<a id="pjoin6-pjoin6_comparator"></a>
## Pjoin6 comparator

Java dispatches to a specialized comparator by type. Rust registers the sort as a custom field with its source held by the key, creates a comparator, obtains both masks for each leaf and selects an ordinal or comparable-long column.

Java comparator factories select no pruning. Rust uses the generic custom-key collector. Host version is sampled during leaf setup.

**Compared paths** · ToParentBlockJoinSortField.java:206–218 ↔ join/sort.rs:196–263,265–296, top_field.rs:3737–3751

**Commits** · `e54b44e37`, `ea3011c85`, `9f565b464`

- ToParentBlockJoinSortField.java L206 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinSortField.java#L206`) · M29710

<a id="pjoin6-pjoin6_string"></a>
## Pjoin6 string

Select a child ordinal from sorted or sorted-set data. Null child defaults cannot win against a present child at 10.6.1. If a configured missing string wins, parent-level ordering applies. Java uses a TermOrdValComparator. Rust resolves the selected term and compares optional byte strings, caching the last ordinal and bytes.

Repeated adjacent ordinals reuse the lookup. Earlier host versions select legacy sentinel behavior. Only a competitive hit needs its value copied to a result slot.

**Compared paths** · ToParentBlockJoinSortField.java:220–244 ↔ join/sort.rs:228–237,265–295,315–335,440–456,481–556,624–679

**Commits** · `e54b44e37`, `ea3011c85`, `9f565b464`

- ToParentBlockJoinSortField.java L220 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinSortField.java#L220`) · M29711, M29712

<a id="pjoin6-pjoin6_integral"></a>
## Pjoin6 integral

Both integer and long leaf comparators select MIN or MAX over filtered child values. Java adapts sorted numeric values, widening a boxed child integer before reduction. Rust uses signed long keys for both, converting defaults once and reading a single numeric or a sorted row.

Assumes values conform to the configured integer width. Missing child mask yields an empty selection. Absent field and incompatible column handling are separate from reduction.

**Compared paths** · ToParentBlockJoinSortField.java:246–300 ↔ join/sort.rs:96–105,225–249,448–468,515–520,568–614

**Commits** · `e54b44e37`, `ea3011c85`, `9f565b464`

- ToParentBlockJoinSortField.java L246 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinSortField.java#L246`) · M29713, M29714, M29715, M29716, M29717, M29718

<a id="pjoin6-pjoin6_floating"></a>
## Pjoin6 floating

For float and double, encode the child default in sortable integer space before selection. Java undoes the sortable-bit transform on the selected value for its typed comparator. Rust compares and emits the signed sortable integer directly and encodes the parent default on the same scale.

Requires sortable child values. Rust result keys expose the encoded integer representation. This compares ordering logic, not interchangeability of raw result types.

**Compared paths** · ToParentBlockJoinSortField.java:302–378 ↔ join/sort.rs:16–21,98–106,238–248,265–268,515–520,596–614, lucene-util numeric_utils.rs:17–27,51–54

**Commits** · `e54b44e37`, `ea3011c85`

- ToParentBlockJoinSortField.java L302 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinSortField.java#L302`) · M29719, M29720, M29721, M29722, M29723, M29724, M29725, M29726

<a id="pjoin6-pjoin6_sort_identity"></a>
## Pjoin6 sort identity

Java equality and hash extend base sort metadata with both producers, child direction and child missing policy. Rust builds a fresh shared source around the cloned configuration. Derived SortField equality includes RewrittenSource, which compares shared allocation identity.

A clone of a built key shares that source. Calling the factory again creates another one. Key comparison alone does not establish any effect on ranking.

**Compared paths** · ToParentBlockJoinSortField.java:380–408 ↔ join/sort.rs:127–155,196–199, top_field.rs:341–359,665–678,790–794

**Commits** · `e54b44e37`, `3953a0eba`, `c32f54288`

- ToParentBlockJoinSortField.java L380 (`java/join/src/java/org/apache/lucene/search/join/ToParentBlockJoinSortField.java#L380`) · M29727, M29728

<a id="pjoin6-pjoin6_accumulator"></a>
## Pjoin6 accumulator

The Java accumulator declares child positioning, reset and increment. Rust uses an optional-value callback plus an initially empty accumulator. The first present child seeds it and later present values use the selected extremum.

These are interface declarations with no Java body. Concrete ordinal and numeric implementations are reviewed separately.

**Compared paths** · ToParentDocValues.java:29–38 ↔ join/sort.rs:63–69,362–365,391–399,454–466

**Commits** · `ea3011c85`, `9f565b464`

- ToParentDocValues.java L31 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L31`) · M29729, M29730, M29731

<a id="pjoin6-pjoin6_sorted_reduce"></a>
## Pjoin6 sorted reduce

Compute whether a missing ordinal should win from MIN or MAX and the missing ordering. Position each filtered child, seed the first ordinal, then take extrema. At 10.6.1 a winning missing child removes the parent value.

No value-bearing children also yields absence. Multi-valued children undergo their own selector before the block reduction.

**Compared paths** · ToParentDocValues.java:50–60,67–88 ↔ join/sort.rs:315–335,386–411,462–465,662–679

**Commits** · `ea3011c85`, `9f565b464`

- ToParentDocValues.java L50 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L50`) · M29732, M29734, M29735, M29736, M29737

<a id="pjoin6-pjoin6_sorted_navigation"></a>
## Pjoin6 sorted navigation

Java exposes the shared iterator's doc ID, skips parents with selected missing ordinals on next and advance, and rejects their exact lookup. Rust computes an optional value for an explicitly requested parent and caches the last requested ID and result.

The Rust comparator does not expose a separate public cursor for enumerating only parents with values. Exact lookup is the closest correspondence.

**Compared paths** · ToParentDocValues.java:62–65,90–108 ↔ join/sort.rs:362–411,446–477

**Commits** · `ea3011c85`, `9f565b464`

- ToParentDocValues.java L62 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L62`) · M29733, M29738, M29739, M29740

<a id="pjoin6-pjoin6_sorted_read"></a>
## Pjoin6 sorted read

Java exposes the selected ordinal and delegates term lookup, value count and cost to the underlying values. Rust uses a negative sentinel for absence, checks ordinal bounds against dictionary size and caches one owned term after a successful lookup.

Java requires a present selection for ordValue. No analogous exposed cost method on the Rust comparator. The dictionary size is independent of parent count.

**Compared paths** · ToParentDocValues.java:110–129 ↔ join/sort.rs:471–496,514–526,682–697

**Commits** · `e54b44e37`, `ea3011c85`

- ToParentDocValues.java L110 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L110`) · M29741, M29742, M29743, M29744

<a id="pjoin6-pjoin6_numeric_reduce"></a>
## Pjoin6 numeric reduce

Java's shorter constructor supplies a null default. Both implementations reduce present child values by MIN or MAX and combine a configured missing value once when at least one contributing child is missing and at least one has a value. Rust does this at block completion, Java when reading longValue.

No real child value means parent absence even when a child default was supplied. A multi-valued Rust row uses a reusable vector.

**Compared paths** · ToParentDocValues.java:140–176,193–202 ↔ join/sort.rs:238–248,362–411,454–461,515–520,596–614

**Commits** · `e54b44e37`, `ea3011c85`, `9f565b464`

- ToParentDocValues.java L140 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L140`) · M29745, M29746, M29747, M29748, M29749, M29753

<a id="pjoin6-pjoin6_numeric_navigation"></a>
## Pjoin6 numeric navigation

Java delegates next, advance, exact positioning and current document to the shared iterator, reporting the underlying numeric values' cost. Rust takes parent IDs from collection, folds on demand and reuses the last result for a repeated read.

No separate Rust parent-value iterator or public cost estimate. A missing selection becomes the configured parent default when materializing a numeric key.

**Compared paths** · ToParentDocValues.java:178–191,204–212 ↔ join/sort.rs:362–382,425–436,448–468,514–520

**Commits** · `ea3011c85`, `9f565b464`

- ToParentDocValues.java L178 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L178`) · M29750, M29751, M29752, M29754, M29755

<a id="pjoin6-pjoin6_iterator"></a>
## Pjoin6 iterator

Java stores the parent set, child cursor and collector. A forward step seeks to the first eligible block, advances through filtered children and returns the next parent with a value. The internal iterator advertises zero cost. Rust stores masks and selector, deriving missing state locally from counts for the requested block.

Java's outer views expose column cost instead. Rust has no independent next-parent traversal in the custom comparator.

**Compared paths** · ToParentDocValues.java:215–265,314–317 ↔ join/sort.rs:249–262,299–306,368–411,425–436

**Commits** · `ea3011c85`, `9f565b464`

- ToParentDocValues.java L215 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L215`) · M29756, M29757, M29758, M29759, M29760, M29763

<a id="pjoin6-pjoin6_exact"></a>
## Pjoin6 exact

An exact request rejects nonparents and finds the start after the preceding parent. Java rejects backward requests and reuses seen state on repeats, otherwise walking filtered children up to the parent. Rust caches a repeated document and probes the child mask across the whole sibling interval. Present and missing counts are separated at 10.6.1.

Java preserves the next child cursor. Rust work depends on sibling distance even for sparse child masks. The pre-10.6.1 host branch counts excluded siblings in its missing test.

**Compared paths** · ToParentDocValues.java:267–312 ↔ join/sort.rs:350–412,448–469

**Commits** · `ea3011c85`, `9f565b464`

- ToParentDocValues.java L267 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L267`) · M29761, M29762

<a id="pjoin6-pjoin6_wrappers"></a>
## Pjoin6 wrappers

Two numeric factories differ by whether a child missing default is supplied. The sorted factory passes a missing-order flag. Rust encodes skip, substitute and absent outcomes in the column state and binds the selected column to the parent and child masks in a leaf comparator.

Both column kinds use the same Rust block fold. Leaf construction is separate from reading the first child.

**Compared paths** · ToParentDocValues.java:319–340 ↔ join/sort.rs:225–263,315–335,415–436,454–468

**Commits** · `e54b44e37`, `ea3011c85`, `9f565b464`

- ToParentDocValues.java L319 (`java/join/src/java/org/apache/lucene/search/join/ToParentDocValues.java#L319`) · M29764, M29765, M29766

