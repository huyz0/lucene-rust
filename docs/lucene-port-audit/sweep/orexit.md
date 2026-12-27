# Timeout checks and reader hooks

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="orexit-exit_terms"></a>
## Exit terms

Forward frequency sums, document count, four capability flags and extrema.

No polling in either.

**Compared paths** · reader/exitable.rs:270–296 and FilterLeafReader.java:124–154 and ExitableDirectoryReader.java:885–892

**Commits** · `2066cf8ba`

- exitable.rs L270 (`crates/lucene-search/src/reader/exitable.rs#L270`) · M79589, M79590, M79591, M79592, M79593, M79594, M79595, M79596, M79597

<a id="orexit-exit_enum"></a>
## Exit enum

Poll at construction then before next calls 16, 32 and onward. Wrapping preserves low bits.

No Java thread interruption equivalent.

**Compared paths** · reader/exitable.rs:312–337 and ExitableDirectoryReader.java:899–935

**Commits** · `2066cf8ba`

- exitable.rs L312 (`crates/lucene-search/src/reader/exitable.rs#L312`) · M79598, M79599, M79600

<a id="orexit-exit_seeks"></a>
## Exit seeks

Forward term, ceiling and exact seeks, frequencies, postings and impacts.

No polling. Offset helper inherits default.

**Compared paths** · reader/exitable.rs:338–358 and FilterLeafReader.java:188–234

**Commits** · `2066cf8ba`

- exitable.rs L338 (`crates/lucene-search/src/reader/exitable.rs#L338`) · M79601, M79602, M79603, M79604, M79605, M79606, M79607

<a id="orexit-exit_state"></a>
## Exit state

Forward ordinals, ordinal seek and saved-state seek.

Support depends on inner enum.

**Compared paths** · reader/exitable.rs:359–370 and FilterLeafReader.java:198–199,213–214,238–249

**Commits** · `d9611e379`, `2066cf8ba`

- exitable.rs L359 (`crates/lucene-search/src/reader/exitable.rs#L359`) · M79608, M79609, M79610, M79611

<a id="orexit-exit_dv_move"></a>
## Exit dv move

Threshold starts at zero. Poll reached doc after next and ordinary advance, target for binary advance and exact advance. Forward ID and cost.

Threshold saturates on sentinel. See EX315.

**Compared paths** · reader/exitable.rs:389–431 and ExitableDirectoryReader.java:121–148,162–188,212–233,257–280,303–326

**Commits** · `2066cf8ba`

- exitable.rs L389 (`crates/lucene-search/src/reader/exitable.rs#L389`) · M79612, M79613, M79614, M79615, M79616, M79617, M79618

<a id="orexit-exit_single"></a>
## Exit single

Forward numeric and binary values, sorted ordinal, dictionary lookup, count and term search.

Movement checks only.

**Compared paths** · reader/exitable.rs:435–458 and ExitableDirectoryReader.java:113–240

**Commits** · `2066cf8ba`

- exitable.rs L435 (`crates/lucene-search/src/reader/exitable.rs#L435`) · M79619, M79620, M79621, M79622, M79623, M79624

<a id="orexit-exit_multi"></a>
## Exit multi

Forward counts, individual longs and ords, optional borrowed batches and sorted-set dictionary operations.

Borrowed batches extend Java. No per-value polling.

**Compared paths** · reader/exitable.rs:462–491 and ExitableDirectoryReader.java:242–331

**Commits** · `2066cf8ba`, `01ce80dd9`

- exitable.rs L462 (`crates/lucene-search/src/reader/exitable.rs#L462`) · M79625, M79626, M79627, M79628, M79629, M79630, M79631, M79632, M79633

<a id="orexit-exit_visit"></a>
## Exit visit

Latch timeout, reject future cells, poll compare and grow plus visits zero and every sixteenth. Suppress callbacks after exit.

Java can throw immediately. Its inside-cell path passes the original visitor.

**Compared paths** · reader/exitable.rs:513–557 and ExitableDirectoryReader.java:786–859

**Commits** · `2066cf8ba`, `9cadb54e4`

- exitable.rs L513 (`crates/lucene-search/src/reader/exitable.rs#L513`) · M79634, M79635, M79636, M79637, M79638, M79639, M79640

<a id="orexit-exit_walk"></a>
## Exit walk

Check before traversal then run intersection or estimate with decorated visitor. Convert latched expiry to error after successful inner return.

Inner errors propagate first. Traversal must return before flag is reported.

**Compared paths** · reader/exitable.rs:561–591 and ExitableDirectoryReader.java:654–657,786–796

**Commits** · `2066cf8ba`

- exitable.rs L561 (`crates/lucene-search/src/reader/exitable.rs#L561`) · M79641, M79642, M79643

<a id="orexit-exit_meta"></a>
## Exit meta

Return underlying min, max, dimensions, indexed dimensions, byte width, size and document count.

Rust getters infallible. Java polls on these calls.

**Compared paths** · reader/exitable.rs:592–612 and ExitableDirectoryReader.java:660–698

**Commits** · `2066cf8ba`

- exitable.rs L592 (`crates/lucene-search/src/reader/exitable.rs#L592`) · M79644, M79645, M79646, M79647, M79648, M79649, M79650

<a id="orexit-exit_vectors"></a>
## Exit vectors

Direct dimensions, counts and value reads for float and byte. Poll at mapped doc ID and move atomic threshold forward by 1000. Java polls its iterator and directly maps ordinals.

Monotone mappings approximate iterator cadence. Random ordinals differ. See EX312 and EX313.

**Compared paths** · reader/exitable.rs:627–670 and ExitableDirectoryReader.java:482–609

**Commits** · `2066cf8ba`

- exitable.rs L627 (`crates/lucene-search/src/reader/exitable.rs#L627`) · M79651, M79652, M79653, M79654, M79655, M79656, M79657, M79658, M79659

<a id="orexit-filter_policy"></a>
## Filter policy

Default hooks return unchanged terms, five doc-values forms and norms. Custom filters opt into graph delegation only when transparent.

Java base forwards nearest search. Rust defaults preserve transformations at the cost detailed in EX312.

**Compared paths** · reader/filter.rs:52–95,105–119 and FilterLeafReader.java:368–380,411–463

**Commits** · `2066cf8ba`, `774c47c43`

- filter.rs L52 (`crates/lucene-search/src/reader/filter.rs#L52`) · M79660, M79661, M79662, M79663, M79664, M79665, M79667, M79668

<a id="orexit-filter_singleton"></a>
## Filter singleton

Default keeps underlying singleton status. Transforming filters must override if cardinality changes. Java timeout wrapper explicitly unwraps and wraps singleton numeric.

Applies to the default policy only.

**Compared paths** · reader/filter.rs:101–103 and ExitableDirectoryReader.java:242–247

**Commits** · `281bac611`

- filter.rs L101 (`crates/lucene-search/src/reader/filter.rs#L101`) · M79666

