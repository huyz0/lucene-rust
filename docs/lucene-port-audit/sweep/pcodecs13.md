# BlockTree enumeration and postings access

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs13-bt-bin"></a>
## Bt bin

Equal width binary search over remaining leaf entries uses unsigned midpoint and checked span. Advance one on final smaller comparison for ceiling and set suffix cursor after selected entry.

Log comparisons. Equal length bytes allow consuming one length for multiple jumps.

**Compared paths** · SegmentTermsEnumFrame.java:659–760 and lucene-codecs/src/blocktree.rs:1302–1368

**Commits** · `eb76a889c`

- blocktree.rs L1302 (`crates/lucene-codecs/src/blocktree.rs#L1302`) · M51214

<a id="pcodecs13-bt-mixed"></a>
## Bt mixed

Scan suffix codes, count terms and resolve child deltas. Greater child during ceiling returns descent flag instead of Java inline descent.

Caller finishes positioning. Exact only does not descend for greater child.

**Compared paths** · SegmentTermsEnumFrame.java:763–846 and lucene-codecs/src/blocktree.rs:1376–1431

**Commits** · `eb76a889c`

- blocktree.rs L1376 (`crates/lucene-codecs/src/blocktree.rs#L1376`) · M51215

<a id="pcodecs13-bt-metadata"></a>
## Bt metadata

Catch up through target ordinal using singleton run remainder or df plus total delta, absolute first pointer and incremental metadata.

Adds grouped postings base once. Docs only uses df as total.

**Compared paths** · SegmentTermsEnumFrame.java:466–511 and lucene-codecs/src/blocktree.rs:1442–1525

**Commits** · `eb76a889c`

- blocktree.rs L1442 (`crates/lucene-codecs/src/blocktree.rs#L1442`) · M51216

<a id="pcodecs13-bt-pool"></a>
## Bt pool

Default empty state. Borrow from one of eight thread assigned mutex slots without waiting. Clear position but preserve stack. Drop prefers deeper stack.

Java creates fresh iterator. Pooled state amortizes allocations and can retain high water buffers.

**Compared paths** · FieldReader.java:139–142 SegmentTermsEnum.java:39–68 and lucene-codecs/src/blocktree.rs:1576–1644,2335–2349

**Commits** · `e0f00a118`

- blocktree.rs L1576 (`crates/lucene-codecs/src/blocktree.rs#L1576`) · M51217, M51218, M51219, M51220, M51247, M51248

<a id="pcodecs13-bt-frames"></a>
## Bt frames

Borrow file and trie slices and access active frame. Checked next depth, append unloaded frames until ordinal exists.

Root maps from sentinel minus one. Growth proportional to depth.

**Compared paths** · SegmentTermsEnum.java:39–68,162–176 and lucene-codecs/src/blocktree.rs:1678–1729

**Commits** · `eb76a889c`

- blocktree.rs L1678 (`crates/lucene-codecs/src/blocktree.rs#L1678`) · M51221, M51222, M51223, M51224, M51225, M51226

<a id="pcodecs13-bt-push"></a>
## Bt push

Populate floor state from trie or legacy FST. Reuse matching loaded frame by original pointer and prefix length with direction dependent rewind. Child without node starts nonfloor.

Load deferred. Explicit checked pointer conversion.

**Compared paths** · SegmentTermsEnum.java:191–230 and lucene-codecs/src/blocktree.rs:1735–1826

**Commits** · `31cb1cb9a`

- blocktree.rs L1735 (`crates/lucene-codecs/src/blocktree.rs#L1735`) · M51227, M51228, M51229, M51230

<a id="pcodecs13-bt-shared"></a>
## Bt shared

Cache nodes by depth. Compare only valid indexed prefix, count outputs for last shared frame then compare remaining bytes. Move and restore node around push.

Unpositioned or inconsistent depth restarts at root.

**Compared paths** · SegmentTermsEnum.java:175–190,300–365 and lucene-codecs/src/blocktree.rs:1830–1896,2009–2019

**Commits** · `eb76a889c`

- blocktree.rs L1830 (`crates/lucene-codecs/src/blocktree.rs#L1830`) · M51231, M51232, M51233, M51234, M51235, M51238

<a id="pcodecs13-bt-exact"></a>
## Bt exact

Fast min and max rejection. Reset after errors. Preparation captures pointer without loading, otherwise scan exact and update position.

Preparation does not prove existence.

**Compared paths** · SegmentTermsEnum.java:396–514 and lucene-codecs/src/blocktree.rs:1903–1918,2021–2038

**Commits** · `eb76a889c`

- blocktree.rs L1903 (`crates/lucene-codecs/src/blocktree.rs#L1903`) · M51236, M51239

<a id="pcodecs13-bt-ceil"></a>
## Bt ceil

Reuse shared path, rewind backward with threshold zero, push output nodes, scan matching floor. Descend to first real term on greater child. At block end use next for successor.

Errors clear position. Equal existing term avoids scan.

**Compared paths** · SegmentTermsEnum.java:515–724 SegmentTermsEnumFrame.java:830–846 and lucene-codecs/src/blocktree.rs:2042–2176

**Commits** · `eb76a889c`

- blocktree.rs L2042 (`crates/lucene-codecs/src/blocktree.rs#L2042`) · M51240, M51241, M51242

<a id="pcodecs13-bt-step"></a>
## Bt step

Advance floor or pop exhausted frames. Resynchronize parent to child pointer as needed and trim valid prefix before descending. Root exhaustion clears and rewinds.

Rust latches EOF until new seek.

**Compared paths** · SegmentTermsEnum.java:881–964 and lucene-codecs/src/blocktree.rs:2179–2271

**Commits** · `eb76a889c`

- blocktree.rs L2179 (`crates/lucene-codecs/src/blocktree.rs#L2179`) · M51243

<a id="pcodecs13-bt-stats"></a>
## Bt stats

Both stats variants request lazy frame metadata using field options and base. Position reports depth, pointer and entry with unpositioned sentinel.

Stats alone still decodes metadata as in Java.

**Compared paths** · SegmentTermsEnum.java:974–1002,1038–1045 and lucene-codecs/src/blocktree.rs:2274–2317

**Commits** · `eb76a889c`

- blocktree.rs L2274 (`crates/lucene-codecs/src/blocktree.rs#L2274`) · M51244, M51245, M51246

<a id="pcodecs13-bt-api"></a>
## Bt api

Advance with stats or borrow term without decoding metadata. Current access gated on positioned state, seeked result includes metadata.

Borrow tied to enum. Fallible calls propagate errors.

**Compared paths** · SegmentTermsEnum.java:881–888,968–1002 and lucene-codecs/src/blocktree.rs:2364–2428,2467–2473

**Commits** · `eb76a889c`

- blocktree.rs L2364 (`crates/lucene-codecs/src/blocktree.rs#L2364`) · M51249, M51250, M51251, M51252, M51253, M51257

<a id="pcodecs13-bt-compat"></a>
## Bt compat

Fallible ceiling records seek count. Convenience next and current map errors to absence, ceiling to end.

Java propagates IOException. Use try APIs to distinguish failure.

**Compared paths** · SegmentTermsEnum.java:515–523,881–888 and lucene-codecs/src/blocktree.rs:2444–2462,2477–2479

**Commits** · `eb76a889c`

- blocktree.rs L2444 (`crates/lucene-codecs/src/blocktree.rs#L2444`) · M51254, M51255, M51256, M51258

<a id="pcodecs13-bt-current"></a>
## Bt current

Check position and decode current state once. Return owned docs, nested positions or flat occurrences from frequencies.

Explicit eager APIs scale with df and occurrences. Java returns cursor.

**Compared paths** · SegmentTermsEnum.java:990–1002 and lucene-codecs/src/blocktree.rs:2494–2564

**Commits** · `41e554d19`

- blocktree.rs L2494 (`crates/lucene-codecs/src/blocktree.rs#L2494`) · M51259, M51260, M51261

<a id="pcodecs13-bt-into"></a>
## Bt into

Caller buffers receive docs and optionally flat occurrences. False off term leaves buffers untouched.

Reusing storage does not remove full decode.

**Compared paths** · SegmentTermsEnum.java:990–1002 and lucene-codecs/src/blocktree.rs:2572–2614

**Commits** · `4e5d6dbe3`

- blocktree.rs L2572 (`crates/lucene-codecs/src/blocktree.rs#L2572`) · M51262, M51263

<a id="pcodecs13-bt-trie"></a>
## Bt trie

Dispatch root, child, output and pointer to sliced in place trie or legacy FST. FST has no trie bytes and mismatched FST access errors.

Legacy floor output handled separately.

**Compared paths** · TrieReader.java:76–100,186–208 and lucene-codecs/src/blocktree.rs:2650–2740

**Commits** · `31cb1cb9a`

- blocktree.rs L2650 (`crates/lucene-codecs/src/blocktree.rs#L2650`) · M51264, M51265, M51266, M51267, M51268, M51269, M51270, M51271

<a id="pcodecs13-bt-field"></a>
## Bt field

Debug summarizes bounds, file length and index kind. Clone shares file and built side index but starts with fresh scratch and snapshots walk count. Borrow bytes plus optional dictionary.

Rust ownership detail. Unbuilt side caches independent after cloning.

**Compared paths** · FieldReader.java:139–157 and lucene-codecs/src/blocktree.rs:2743–2750,2803–2859

**Commits** · `3e6022982`

- blocktree.rs L2743 (`crates/lucene-codecs/src/blocktree.rs#L2743`) · M51272, M51273, M51274, M51275, M51276

<a id="pcodecs13-bt-hidden"></a>
## Bt hidden

Expose field payload flag. Optional hidden term set masks exact lookup before pooled seek. Infallible wrapper folds failure into absence.

Rust view applies to exact lookup. Iteration explicitly lists original terms.

**Compared paths** · SegmentTermsEnum.java:509–514 and lucene-codecs/src/blocktree.rs:2862–2864,2898–2922,3660–3675

**Commits** · `d58091e01`

- blocktree.rs L2862 (`crates/lucene-codecs/src/blocktree.rs#L2862`) · M51277, M51279, M51280, M51281

<a id="pcodecs13-bt-prefetch"></a>
## Bt prefetch

Borrow file or return one byte at prepared block pointer for prefetch. Hidden terms suppressed. Fresh preparation state per request.

Candidate block only, no suffix verification.

**Compared paths** · SegmentTermsEnum.java:504–514 and lucene-codecs/src/blocktree.rs:2925–2951

**Commits** · `08765a319`

- blocktree.rs L2925 (`crates/lucene-codecs/src/blocktree.rs#L2925`) · M51282, M51283

<a id="pcodecs13-bt-state"></a>
## Bt state

Project exact state into metadata only or stats and metadata pair.

No postings read by these adapters.

**Compared paths** · SegmentTermsEnum.java:1038–1045 and lucene-codecs/src/blocktree.rs:2960–2984

**Commits** · `7867edc49`

- blocktree.rs L2960 (`crates/lucene-codecs/src/blocktree.rs#L2960`) · M51284, M51286

<a id="pcodecs13-bt-or"></a>
## Bt or

Pulse singleton directly into bounded word array, otherwise reset or create docs only cursor and advance into window. Tail first doc delegates to input.

Caller provides window storage. Tail helper is optional.

**Compared paths** · Lucene104PostingsReader.java:643,971–990 and lucene-codecs/src/blocktree.rs:2994–3044

**Commits** · `ce1e62a3a`

- blocktree.rs L2994 (`crates/lucene-codecs/src/blocktree.rs#L2994`) · M51287, M51288

<a id="pcodecs13-bt-cursors"></a>
## Bt cursors

Reuse resets existing lazy cursor with flags. Empty reuse slot rejects pulsed df. General lazy constructor explicitly selects singleton cursor.

Caller must use appropriate singleton route.

**Compared paths** · SegmentTermsEnum.java:990–1002 Lucene104PostingsReader.java:504,643 and lucene-codecs/src/blocktree.rs:3052–3087,3123–3149

**Commits** · `07077ad8f`

- blocktree.rs L3052 (`crates/lucene-codecs/src/blocktree.rs#L3052`) · M51289, M51292

<a id="pcodecs13-bt-eager"></a>
## Bt eager

Known state bypasses dictionary seek and yields owned postings and optionally nested positions.

Full list memory, lazy alternative adjacent.

**Compared paths** · SegmentTermsEnum.java:990–1002 and lucene-codecs/src/blocktree.rs:3091–3119

**Commits** · `d9611e379`

- blocktree.rs L3091 (`crates/lucene-codecs/src/blocktree.rs#L3091`) · M51290, M51291

<a id="pcodecs13-bt-pattern"></a>
## Bt pattern

Iterator initializes pooled state. Wildcard stats project richer state. Compiled dispatch none, all, single, normal follows Java with boxed DFA for normal.

Missing runnable maps to empty. Wildcard path selected separately.

**Compared paths** · FieldReader.java:139–142 CompiledAutomaton.java:348–363 and lucene-codecs/src/blocktree.rs:3153–3211

**Commits** · `a2d493b08`

- blocktree.rs L3153 (`crates/lucene-codecs/src/blocktree.rs#L3153`) · M51293, M51294, M51295, M51296

