# Field norms, fuzzy expansion and ordinal maps

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="onorm-onorm-binary-layout"></a>
## Onorm binary layout

Detect dense zero-width constants as offset and count. Slice sparse membership bytes only for populated nondense entries. Obtain one-byte values by checked offset and count for direct or ordinal indexing.

Bounds failures decline the shortcut and leave errors to the general reader. No eager membership decoding.

**Compared paths** · Lucene90NormsProducer.java:222–256,378–463 and field_norms.rs:117–132,166–180

**Commits** · `eb76a889c`, `cea55bc79`, `ac2e7b970`, `fe1398d96`

- field_norms.rs L117 (`crates/lucene-search/src/field_norms.rs#L117`) · M76017, M76018, M76021, M76022

<a id="onorm-onorm-bm25-table"></a>
## Onorm bm25 table

Decode all 256 norm bytes into a process-wide length table. Compute reciprocals at the default k1 and b for each average and wrap them in a shared array. Fixed 256-entry construction and constant-time scoring lookup.

Sharing requires an identical average. Custom parameters use their own scorer.

**Compared paths** · BM25Similarity.java:107–117,172–187 and field_norms.rs:153–162,186–201

**Commits** · `12ea3c260`, `4cc060492`, `39b53be1a`

- field_norms.rs L153 (`crates/lucene-search/src/field_norms.rs#L153`) · M76020, M76023, M76024

<a id="onorm-onorm-stats"></a>
## Onorm stats

Use sum total term frequency divided by document count or a supplied average. Attach the prebuilt or newly computed inverse table, shared decoded lengths and codec shape shortcuts to a borrowed file.

The caller chooses segment statistics or a reader-wide average. Nonpositive document count uses the unit fallback.

**Compared paths** · IndexSearcher.java:1157–1173, BM25Similarity.java:107–109,179–185 and field_norms.rs:234–245,290–318

**Commits** · `3953edfd8`, `eb76a889c`, `4cc060492`

- field_norms.rs L234 (`crates/lucene-search/src/field_norms.rs#L234`) · M76025, M76028, M76029

<a id="onorm-onorm-omitted"></a>
## Onorm omitted

Represent omitted norms with a synthetic dense constant one covering maxDoc. Preserve actual average and optionally share its inverse table.

This is the scoring fallback, independent of a stored norms iterator used for field existence.

**Compared paths** · TermScorer.java:98–104,156–166, BM25Similarity.java:179–185 and field_norms.rs:256–272

**Commits** · `7156d8a8f`, `4cc060492`

- field_norms.rs L256 (`crates/lucene-search/src/field_norms.rs#L256`) · M76026, M76027

<a id="onorm-onorm-text"></a>
## Onorm text

Keep the text numeric cursor in the norms descriptor alongside the shared tables. Use placeholder binary metadata and disable dense, constant and sparse binary shortcuts.

Custom scoring can read the full signed value. Only byte-based scoring narrows it.

**Compared paths** · SimpleTextNormsFormat.java:56–68, TermScorer.java:98–104 and field_norms.rs:323–340

**Commits** · `ac04e49f8`

- field_norms.rs L323 (`crates/lucene-search/src/field_norms.rs#L323`) · M76030

<a id="onorm-onorm-legacy"></a>
## Onorm legacy

When only norm bytes are supplied, scan maxDoc once with one monotone cursor, excluding masked or absent values. Sum decoded lengths in double precision, substitute one for an empty population, then build the inverse table.

Documented approximation. Lossy norm decoding and optional live masking differ from collection statistics.

**Compared paths** · IndexSearcher.java:1157–1173, BM25Similarity.java:107–117 and field_norms.rs:342–410

**Commits** · `78b90f7d0`, `3953edfd8`, `eb76a889c`

- field_norms.rs L365 (`crates/lucene-search/src/field_norms.rs#L365`) · M76031

<a id="onorm-onorm-cursor"></a>
## Onorm cursor

Construct either borrowed or owning cursor state, initializing sparse DISI metadata and cloning text position state if present. Flag sparse entries for ascending access. One-shot helpers start a fresh cursor before lookup.

An ordered scoring loop can reuse state. Individual lookups do not share a mutable cursor.

**Compared paths** · CodecReader.java:211–222, Lucene90NormsProducer.java:378–456 and field_norms.rs:421–498

**Commits** · `eb76a889c`, `3fc5f8940`, `ac04e49f8`

- field_norms.rs L421 (`crates/lucene-search/src/field_norms.rs#L421`) · M76032, M76033, M76034, M76035, M76036

<a id="onorm-onorm-reuse"></a>
## Onorm reuse

Permit lookup sharing only for binary entries with matching slice identity, field number, offset and inverse table. Compare table pointers before falling back to 256 float comparisons.

Rust conjunction optimization assumes consistent codec metadata. Text cursors stay independent.

**Compared paths** · TermScorer.java:98–104, BM25Similarity.java:179–185, bulk_scorer.rs:416 and field_norms.rs:504–513

**Commits** · `9f5c469df`

- field_norms.rs L504 (`crates/lucene-search/src/field_norms.rs#L504`) · M76037

<a id="onorm-onorm-byte"></a>
## Onorm byte

Read a text value, dense byte or constant, otherwise use a sparse ordinal with in-block acceleration and a full advance fallback. Reset on a backward document. Membership drops the optional payload without substituting a default.

The codec lookup owns unsupported shapes and range errors. A missing sparse member is a valid negative result.

**Compared paths** · Lucene90NormsProducer.java:378–466, FieldExistsQuery.java:169–182 and field_norms.rs:534–587,697–699

**Commits** · `eb76a889c`, `cea55bc79`, `fe1398d96`, `ac04e49f8`

- field_norms.rs L534 (`crates/lucene-search/src/field_norms.rs#L534`) · M76038, M76042

<a id="onorm-onorm-long"></a>
## Onorm long

Expose dense bytes when available. Sign extend stored bytes and preserve full wider or text values. Dense batches gather directly, constants fill once, and scalar fallback substitutes one for missing values.

Fast batch range checks rely on ascending IDs. Sparse or text errors propagate.

**Compared paths** · Lucene90NormsProducer.java:378–494, NumericDocValues.java:82–110, TermScorer.java:156–166 and field_norms.rs:594–681

**Commits** · `e9bee5e6a`, `65887edd6`, `ac04e49f8`, `cea55bc79`

- field_norms.rs L594 (`crates/lucene-search/src/field_norms.rs#L594`) · M76039, M76040, M76041

<a id="onorm-onorm-reciprocal"></a>
## Onorm reciprocal

Index the default reciprocal table by byte or constant. The slow path recomputes a unit-length reciprocal for a missing norm. Bound all values by folding over 256 entries plus the fallback. Expose the table, decoded length and average.

The maximum is independent of actual block impacts. Missing membership and a default scoring length remain separate.

**Compared paths** · BM25Similarity.java:179–185,228–237,281, MaxScoreCache.java:82 and field_norms.rs:705–734,820–857

**Commits** · `eb76a889c`, `db6423472`, `1b50f2d87`, `7867edc49`

- field_norms.rs L705 (`crates/lucene-search/src/field_norms.rs#L705`) · M76043, M76044, M76046, M76047, M76048, M76049

<a id="onorm-onorm-batch"></a>
## Onorm batch

Clear output and gather dense reciprocals or repeat a constant once per ascending document. Sparse constants test membership and sparse bytes resolve ordinals in the current block before scalar fallback. Work scales with batch size and cursor movement.

Block changes, absent values and rewinds require the slow path. Text avoids the binary constant shortcut.

**Compared paths** · TermScorer.java:156–166, BM25Similarity.java:241–258 and field_norms.rs:744–816

**Commits** · `7867edc49`, `8cc409398`, `fe1398d96`, `ac04e49f8`

- field_norms.rs L744 (`crates/lucene-search/src/field_norms.rs#L744`) · M76045

<a id="onorm-onorm-length-fixture"></a>
## Onorm length fixture

Check the norm-only constructor with no live members, a dense three-byte decode including byte 25 and an explicitly empty field. Assert unit fallback or decoded lengths.

Static fixture review. The all-deleted case describes the optional masked averaging constructor.

**Compared paths** · BM25Similarity.java:107–117, TermScorer.java:98–104 and field_norms/tests.rs:634–668

**Commits** · `cf85e49ba`, `78b90f7d0`

- tests.rs L634 (`crates/lucene-search/src/field_norms/tests.rs#L634`) · M76012, M76013, M76014

<a id="onorm-onorm-cursor-fixture"></a>
## Onorm cursor fixture

Write sparse IDs 0,3,8 and probe backwards across absences. Check dense constant seven against generic decoding, scalar and batched lookups, inverse table access, errors past the end and ordinary-byte exclusion.

Backward probes verify an explicit Rust reset capability. These fixtures do not measure cursor cost.

**Compared paths** · Lucene90NormsProducer.java:378–405,441–468, NumericDocValues.java:82–110 and field_norms/tests.rs:671–732

**Commits** · `8d85cb797`, `cea55bc79`

- tests.rs L671 (`crates/lucene-search/src/field_norms/tests.rs#L671`) · M76015, M76016

<a id="onorm-onorm-fuzzy-definition"></a>
## Onorm fuzzy definition

Store the shared analyzer, ordered field settings and queue size. Compare analyzer identity and settings independently of the hash seed, include that seed in Debug, display null and embed as an extended clause. Accept only integral edit budgets 0 through 2.

Field may be absent. Negative prefix checks wait for a real token and maximum queue size checks wait for rewrite.

**Compared paths** · FuzzyLikeThisQuery.java:76–111,174–190,363–376 and fuzzy_like_this.rs:71–104,204–245

**Commits** · `041d4c096`

- fuzzy_like_this.rs L71 (`crates/lucene-search/src/fuzzy_like_this.rs#L71`) · M76927, M76928, M76929, M76930, M76937, M76938

<a id="onorm-onorm-fuzzy-order"></a>
## Onorm fuzzy order

Use lower score first with later UTF-16 field and unsigned term bytes losing ties, for both borrowed and owned candidates. Compute the wrapping Java field and seeded byte hash for source order.

Hash bucket order depends on the JVM seed. Tied scores are ordered separately from bucket iteration.

**Compared paths** · FuzzyLikeThisQuery.java:340–363, Term.java:147–168 and fuzzy_like_this.rs:119–143,176–184

**Commits** · `041d4c096`

- fuzzy_like_this.rs L119 (`crates/lucene-search/src/fuzzy_like_this.rs#L119`) · M76931, M76932, M76933, M76935

<a id="onorm-onorm-fuzzy-reader"></a>
## Onorm fuzzy reader

Sum exact segment seeks for term frequency in documents, including deleted postings. Derive live document population from each segment size or mask cardinality. Validate max terms and feed field lists to a bounded shared queue.

A caller supplying FuzzyReader controls population directly. The queue grows with insertions up to the request limit.

**Compared paths** · BaseCompositeReader.java:142–161,197–207, FuzzyLikeThisQuery.java:201–216,283–292, PriorityQueue.java:79–96 and fuzzy_like_this.rs:163–173,189–200,253–275

**Commits** · `041d4c096`, `c03e0ac35`

- fuzzy_like_this.rs L163 (`crates/lucene-search/src/fuzzy_like_this.rs#L163`) · M76934, M76936, M76939, M76940

<a id="onorm-onorm-fuzzy-analyzer"></a>
## Onorm fuzzy analyzer

Create field-aware token stream, reset, copy terms in emission order, finish and propagate analysis errors. Test helper builds the standard analyzer.

The Rust temporary list includes duplicate tokens before the field-level processed set.

**Compared paths** · FuzzyLikeThisQuery.java:193–213,247–253 and fuzzy_like_this.rs:454–472

**Commits** · `041d4c096`, `c03e0ac35`

- fuzzy_like_this.rs L454 (`crates/lucene-search/src/fuzzy_like_this.rs#L454`) · M76945, M76946

<a id="onorm-onorm-fuzzy-expansion"></a>
## Onorm fuzzy expansion

Skip missing fields and repeated source tokens. Merge leaf candidates by term in an ordered map with summed document frequencies. Apply delayed edit tightening while scanning the merged terms, keep 50 variants, square the similarity and multiply by the source or mean-variant Classic IDF.

Map storage scales with distinct initial matches. Queue capacity and enumeration work are separate.

**Compared paths** · FuzzyLikeThisQuery.java:193–251, FuzzyTermsEnum.java:166–277, MultiTerms.java:136–151, ClassicSimilarity.java:67–70 and fuzzy_like_this.rs:338–451

**Commits** · `041d4c096`

- fuzzy_like_this.rs L338 (`crates/lucene-search/src/fuzzy_like_this.rs#L338`) · M76943, M76944

<a id="onorm-onorm-fuzzy-groups"></a>
## Onorm fuzzy groups

Drain global winners, reject invalid selected boosts, hash by field and source, preserve queue order inside groups and order groups by simulated Java buckets. Emit singleton or nested optional clauses with constant score or a term carrying document frequency one.

Direct construction and searcher-level rewrite perform different checks. Artificial term statistics must be interpreted by the receiving scorer.

**Compared paths** · FuzzyLikeThisQuery.java:255–331, BooleanQuery.java:74–86, mlt.rs:120–136 and fuzzy_like_this.rs:277–335

**Commits** · `041d4c096`, `774c47c43`

- fuzzy_like_this.rs L277 (`crates/lucene-search/src/fuzzy_like_this.rs#L277`) · M76941, M76942

<a id="onorm-onorm-fuzzy-group-fixture"></a>
## Onorm fuzzy group fixture

Generate 1 to 1024 source IDs across two fields with two variants each. Assert one lookup per winner, two groups per ID and two optional members in every group.

The fixture exercises internal grouping directly, including large inputs. It does not execute the resulting query.

**Compared paths** · FuzzyLikeThisQuery.java:293–332 and fuzzy_like_this.rs:475–505

**Commits** · `774c47c43`

- fuzzy_like_this.rs L475 (`crates/lucene-search/src/fuzzy_like_this.rs#L475`) · M76947

<a id="onorm-onorm-fuzzy-settings-fixture"></a>
## Onorm fuzzy settings fixture

Inspect rejection of fractional, out-of-range and NaN edit budgets. Confirm null field storage, seed-independent equality, extended conversion, queue-size failures and empty-reader rewrite at zero capacity.

These are source-level checks. Negative prefix validation needs an enumerated field and token.

**Compared paths** · FuzzyLikeThisQuery.java:88–111,174–190,283–292,370–379, PriorityQueue.java:79–96 and fuzzy_like_this.rs:508–573

**Commits** · `041d4c096`

- fuzzy_like_this.rs L508 (`crates/lucene-search/src/fuzzy_like_this.rs#L508`) · M76948, M76949, M76950

<a id="onorm-onorm-fuzzy-score-fixture"></a>
## Onorm fuzzy score fixture

Verify lower scores lose and larger fields or bytes lose on equal score. Check smoothed log IDF at zero, an ordinary ratio and the largest positive signed document count.

Only ASCII order and selected scalar examples are asserted.

**Compared paths** · FuzzyLikeThisQuery.java:358–363, ClassicSimilarity.java:67–70 and fuzzy_like_this.rs:576–596

**Commits** · `041d4c096`

- fuzzy_like_this.rs L576 (`crates/lucene-search/src/fuzzy_like_this.rs#L576`) · M76951, M76952

<a id="onorm-onorm-ordinal-publication"></a>
## Onorm ordinal publication

Protect reader-local entries with a mutex. Return shared references by key and publish the first complete build, reusing an existing winner on races. Recover an inner map from a poisoned lock.

Concurrent builders may overlap outside the critical section. Java associates the map with a reader cache key.

**Compared paths** · MultiDocValues.java:622–630, OrdinalMap.java:125–137, directory_reader.rs:2967–2979 and global_ords.rs:28–44

**Commits** · `1651c7133`

- global_ords.rs L28 (`crates/lucene-search/src/global_ords.rs#L28`) · M76953, M76954

<a id="onorm-onorm-ordinal-column"></a>
## Onorm ordinal column

Scan for the field, choose a regular sorted or singleton sorted-set numeric reader, or open multi-valued ordinals with their dictionary. Distinguish incompatible doc values from absence. Dictionary-only helpers optionally skip segments backed by keyword runs.

Rust can return an explicit absent variant and treats a field with no values as empty. Keyword runs are a local extension.

**Compared paths** · DocValues.java:325–336, MultiDocValues.java:594–628,640–675 and global_ords.rs:56–130

**Commits** · `597aa222e`, `baebcd38f`

- global_ords.rs L56 (`crates/lucene-search/src/global_ords.rs#L56`) · M76955, M76956, M76957, M76958

<a id="onorm-onorm-ordinal-build"></a>
## Onorm ordinal build

Borrow readers and merge ascending term cursors using one current term per leaf. Assign forward global IDs and compute representative arrays using final dictionary sizes. Optional retained terms are bounded by both count and cumulative bytes at 65536.

The captured ordinal-map changes select weighted representatives. The term-retention limit is independent of the mapping arrays.

**Compared paths** · OrdinalMap.java:127–177,268–365, global_ords.rs:167–189,294–336 and ordinal_map.rs:336–429

**Commits** · `baebcd38f`, `597aa222e`, `536939dfa`, `7b249a977`

- global_ords.rs L167 (`crates/lucene-search/src/global_ords.rs#L167`) · M76960, M76961

<a id="onorm-onorm-ordinal-access"></a>
## Onorm ordinal access

Borrow or share the map, expose retention and run policy, binary-search retained bytes for a global ordinal, and forward lookups of local mappings and representative segment and ordinal.

A missing retained dictionary also yields no reverse term lookup. Map accessors return optional results for invalid indices.

**Compared paths** · OrdinalMap.java:400–423 and global_ords.rs:156–158,193–212,266–278

**Commits** · `baebcd38f`, `597aa222e`

- global_ords.rs L156 (`crates/lucene-search/src/global_ords.rs#L156`) · M76959, M76962, M76963, M76964, M76965, M76967, M76968, M76969

<a id="onorm-onorm-ordinal-remap"></a>
## Onorm ordinal remap

Require retained terms, create cursors for new dictionaries, share existing segment arrays and resolve additional ordered terms by successive lower bounds. Share the inverse for a preserved prefix with sufficiently light additions, otherwise rebuild representatives in descending size order.

A changed term set forces a rebuild. Cross-view reuse is a Rust extension to the Java merge. Weighted selection reflects the captured source changes.

**Compared paths** · OrdinalMap.java:60–111,268–349, global_ords.rs:222–263 and ordinal_map.rs:441–539

**Commits** · `baebcd38f`, `7b249a977`

- global_ords.rs L222 (`crates/lucene-search/src/global_ords.rs#L222`) · M76966

