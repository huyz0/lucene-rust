# Adaptive doc values selection and buffered updates

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pindex91-pi91_62819"></a>
## Pi91 62819

Rust-only auto mode accumulates absolute extrema per 1024 values and carries remainders across flushes. Java returns the default DV format.

Linear scan and up to 1023 logical leftover values per field plus ranges.

**Compared paths** · adaptive_auto.rs:52–83 vs Lucene104Codec.java:192–194

**Commits** · `bef9a92eb`

- adaptive_auto.rs L52 (`crates/lucene-index/src/adaptive_auto.rs#L52`) · M62819, M62820

<a id="pindex91-pi91_62821"></a>
## Pi91 62821

Restore a parseable boolean commit choice or start a mutex-protected sample. Read through poisoned mutex.

Index-wide persistence means workload drift cannot trigger a new decision here.

**Compared paths** · adaptive_auto.rs:103–127 vs Lucene104Codec.java:192–194

**Commits** · `bef9a92eb`

- adaptive_auto.rs L103 (`crates/lucene-index/src/adaptive_auto.rs#L103`) · M62821, M62822, M62823

<a id="pindex91-pi91_62824"></a>
## Pi91 62824

Observe dense numeric slices in full, discard tails for absent fields and decide once cumulative docs reach 65536.

Membership scans scale with historical and current field counts. Threshold is checked after the flush.

**Compared paths** · adaptive_auto.rs:134–169 vs Lucene104Codec.java:192–194

**Commits** · `bef9a92eb`

- adaptive_auto.rs L134 (`crates/lucene-index/src/adaptive_auto.rs#L134`) · M62824

<a id="pindex91-pi91_62825"></a>
## Pi91 62825

Expose optional choice. Require 16 full windows and nonzero whole span then select upper median below one quarter by partial selection.

One qualifying column enables all. Single extreme values can inflate denominator.

**Compared paths** · adaptive_auto.rs:172–192 vs Lucene104Codec.java:192–194

**Commits** · `bef9a92eb`

- adaptive_auto.rs L172 (`crates/lucene-index/src/adaptive_auto.rs#L172`) · M62825, M62826

<a id="pindex91-pi91_62827"></a>
## Pi91 62827

Feed sequential and scrambled series across flushes and check decision boundary.

Final ordered helper call restarts its counter. No ranking impact asserted.

**Compared paths** · adaptive_auto.rs:199–227 vs Lucene104Codec.java:192–194

**Commits** · `bef9a92eb`

- adaptive_auto.rs L199 (`crates/lucene-index/src/adaptive_auto.rs#L199`) · M62827, M62828, M62829, M62830

<a id="pindex91-pi91_62831"></a>
## Pi91 62831

Check one ordered field among shuffled data, partial windows of 3000 and 500 and clearing a missing field tail.

Gap fixture has no completed ranges.

**Compared paths** · adaptive_auto.rs:230–268 vs Lucene104Codec.java:192–194

**Commits** · `bef9a92eb`

- adaptive_auto.rs L230 (`crates/lucene-index/src/adaptive_auto.rs#L230`) · M62831, M62832, M62833

<a id="pindex91-pi91_62834"></a>
## Pi91 62834

Exercise sparse and constant exclusions, minimum windows, persisted true and bad metadata and alternating signed extremes.

Extreme fixture spreads extremes across all windows.

**Compared paths** · adaptive_auto.rs:271–318 vs Lucene104Codec.java:192–194

**Commits** · `bef9a92eb`

- adaptive_auto.rs L271 (`crates/lucene-index/src/adaptive_auto.rs#L271`) · M62834, M62835, M62836

<a id="pindex91-pi91_62837"></a>
## Pi91 62837

Capture resolver behind shared pointer and return segment-local IDs in a vector. Java consumes scorer iterator.

Caller must provide live ascending IDs. Output memory grows with hits as recorded in EX211.

**Compared paths** · buffered_updates/search.rs:17–25 vs FrozenBufferedUpdates.java:386–423

**Commits** · `7abe6439c`

- search.rs L17 (`crates/lucene-index/src/buffered_updates/search.rs#L17`) · M62837, M62838

<a id="pindex91-pi91_62839"></a>
## Pi91 62839

Measure inline resolver size, derive erased allocation key and print generic name.

External captured allocations are invisible to this estimator.

**Compared paths** · buffered_updates/search.rs:27–39 vs BufferedUpdates.java:110–116

**Commits** · `7abe6439c`

- search.rs L27 (`crates/lucene-index/src/buffered_updates/search.rs#L27`) · M62839, M62840, M62841

<a id="pindex91-pi91_62842"></a>
## Pi91 62842

Use one allocation identity for equality, hashing and total order. Java query keys follow query equality.

Clones coalesce. Independently constructed equivalent scorers remain distinct.

**Compared paths** · buffered_updates/search.rs:43–61 vs BufferedUpdates.java:64–65

**Commits** · `7abe6439c`

- search.rs L43 (`crates/lucene-index/src/buffered_updates/search.rs#L43`) · M62842, M62843, M62844, M62845

<a id="pindex91-pi91_62846"></a>
## Pi91 62846

Construct byte terms and check one-based sequence, skips and defensive negative and huge jumps.

Boundary includes first increment beyond skip ceiling.

**Compared paths** · buffered_updates/tests.rs:4–50 vs DocumentsWriterDeleteQueue.java:567–590

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L4 (`crates/lucene-index/src/buffered_updates/tests.rs#L4`) · M62846, M62847, M62848, M62849

<a id="pindex91-pi91_62850"></a>
## Pi91 62850

Check descending and rising duplicate limits, private cutoff and global unlimited entry then second empty freeze.

Fixture compares buffer semantics before disk application.

**Compared paths** · buffered_updates/tests.rs:53–83 vs BufferedUpdates.java:118–132

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L53 (`crates/lucene-index/src/buffered_updates/tests.rs#L53`) · M62850, M62851, M62852

<a id="pindex91-pi91_62853"></a>
## Pi91 62853

Verify private name and term and query limits then buffer reset.

Java requires private terms consumed before packet construction.

**Compared paths** · buffered_updates/tests.rs:86–107 vs FrozenBufferedUpdates.java:82–100

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L86 (`crates/lucene-index/src/buffered_updates/tests.rs#L86`) · M62853, M62854

<a id="pindex91-pi91_62855"></a>
## Pi91 62855

Check one-based pushes, age eligibility and equal-generation cutoff.

Only explicit stream constructor used.

**Compared paths** · buffered_updates/tests.rs:110–146 vs FrozenBufferedUpdates.java:386–396

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L110 (`crates/lucene-index/src/buffered_updates/tests.rs#L110`) · M62855, M62856, M62857

<a id="pindex91-pi91_62858"></a>
## Pi91 62858

Inspect numeric set and reset order and binary bytes in separate buffer.

No multi-update compaction coverage.

**Compared paths** · buffered_updates/tests.rs:149–192 vs BufferedUpdates.java:134–156

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L149 (`crates/lucene-index/src/buffered_updates/tests.rs#L149`) · M62858, M62859

<a id="pindex91-pi91_62860"></a>
## Pi91 62860

Verify queue clear, generation continuity and ordered packet handoff.

Rust intentionally retains generation after clear where Java resets.

**Compared paths** · buffered_updates/tests.rs:195–245 vs BufferedUpdatesStream.java:67–108

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L195 (`crates/lucene-index/src/buffered_updates/tests.rs#L195`) · M62860, M62861, M62862

<a id="pindex91-pi91_62863"></a>
## Pi91 62863

Check cross-field term order and empty packet.

Logical order only.

**Compared paths** · buffered_updates/tests.rs:248–265 vs FrozenBufferedUpdates.java:82–110

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L248 (`crates/lucene-index/src/buffered_updates/tests.rs#L248`) · M62863, M62864

<a id="pindex91-pi91_62865"></a>
## Pi91 62865

Charge one estimate per parked buffer plus global and stop after unparking.

Checks accounting arithmetic rather than allocated bytes.

**Compared paths** · buffered_updates/tests.rs:268–286 vs DocumentsWriterDeleteQueue.java:558–565

**Commits** · `1b77477b1`, `99ec1559e`

- tests.rs L268 (`crates/lucene-index/src/buffered_updates/tests.rs#L268`) · M62865

<a id="pindex91-pi91_62866"></a>
## Pi91 62866

Own term field and bytes and sum inline size and capacities with saturation.

Per-object estimate excludes allocator and Arc overhead.

**Compared paths** · buffered_updates.rs:103–121 vs BufferedUpdates.java:176–182

**Commits** · `eb76a889c`, `99ec1559e`

- buffered_updates.rs L103 (`crates/lucene-index/src/buffered_updates.rs#L103`) · M62866, M62867, M62868

<a id="pindex91-pi91_62869"></a>
## Pi91 62869

Recursive enum charge includes ranges and logical child list, unlike fixed Java query estimate.

Inline Term may count twice while spare child capacity and captured heaps can be missed.

**Compared paths** · buffered_updates.rs:159–183 vs BufferedUpdates.java:110–116

**Commits** · `eb76a889c`, `99ec1559e`

- buffered_updates.rs L159 (`crates/lucene-index/src/buffered_updates.rs#L159`) · M62869

<a id="pindex91-pi91_62870"></a>
## Pi91 62870

Charge buffered record, key and field and optional binary capacity. Borrow term and field and discriminate update kind.

Embedded term inline bytes already reside in BufferedUpdate.

**Compared paths** · buffered_updates.rs:211–243 vs BufferedUpdates.java:134–156

**Commits** · `eb76a889c`, `99ec1559e`

- buffered_updates.rs L211 (`crates/lucene-index/src/buffered_updates.rs#L211`) · M62870, M62871, M62872, M62873

<a id="pindex91-pi91_62875"></a>
## Pi91 62875

Probe borrowed key then raise existing maximum or share Arc on miss.

Protects against out-of-order replacement. New key may hash twice.

**Compared paths** · buffered_updates.rs:324–342 vs BufferedUpdates.java:118–132

**Commits** · `eb76a889c`, `99ec1559e`

- buffered_updates.rs L324 (`crates/lucene-index/src/buffered_updates.rs#L324`) · M62875, M62876

<a id="pindex91-pi91_62877"></a>
## Pi91 62877

Replace cutoff by query equality like Java put.

Search predicate equality uses allocation identity.

**Compared paths** · buffered_updates.rs:345–347 vs BufferedUpdates.java:110–116

**Commits** · `eb76a889c`, `99ec1559e`

- buffered_updates.rs L345 (`crates/lucene-index/src/buffered_updates.rs#L345`) · M62877

<a id="pindex91-pi91_62878"></a>
## Pi91 62878

Append in order per destination field preserving resets and cloning keys and binary bytes.

No constant numeric or common field compression here.

**Compared paths** · buffered_updates.rs:352–380 vs FieldUpdatesBuffer.java:182–228

**Commits** · `eb76a889c`, `99ec1559e`

- buffered_updates.rs L352 (`crates/lucene-index/src/buffered_updates.rs#L352`) · M62878

<a id="pindex91-pi91_62879"></a>
## Pi91 62879

Check terms, queries and update count then clear all or terms only.

Hash map backing capacity remains allocated.

**Compared paths** · buffered_updates.rs:383–408 vs BufferedUpdates.java:158–172

**Commits** · `eb76a889c`, `99ec1559e`

- buffered_updates.rs L383 (`crates/lucene-index/src/buffered_updates.rs#L383`) · M62879, M62880, M62881

<a id="pindex91-pi91_62882"></a>
## Pi91 62882

Snapshot shares term allocations and clones query and update entries.

Take path separately drains to avoid deep copying.

**Compared paths** · buffered_updates.rs:437–456 vs FrozenBufferedUpdates.java:82–110

**Commits** · `eb76a889c`, `a7852e477`

- buffered_updates.rs L437 (`crates/lucene-index/src/buffered_updates.rs#L437`) · M62882

<a id="pindex91-pi91_62884"></a>
## Pi91 62884

Sort term pairs and also query keys and field names. Java prefix codes ordered terms and finishes update buffers.

Per-field arrival order retained. Sorting additional buckets costs comparisons.

**Compared paths** · buffered_updates.rs:471–494 vs FrozenBufferedUpdates.java:88–107

**Commits** · `eb76a889c`, `a7852e477`

- buffered_updates.rs L471 (`crates/lucene-index/src/buffered_updates.rs#L471`) · M62884

<a id="pindex91-pi91_62885"></a>
## Pi91 62885

Use generation zero for unpublished flush, check buckets, guard stamping and access with debug assertions.

Outside debug builds caller maintains the sentinel invariant.

**Compared paths** · buffered_updates.rs:500–523 vs FrozenBufferedUpdates.java:506–516

**Commits** · `eb76a889c`, `a7852e477`

- buffered_updates.rs L500 (`crates/lucene-index/src/buffered_updates.rs#L500`) · M62885, M62886, M62887, M62888

<a id="pindex91-pi91_62889"></a>
## Pi91 62889

Include older and equal segments, honor bound only at equal generation.

Private segment targeting also needs caller selection.

**Compared paths** · buffered_updates.rs:536–554 vs FrozenBufferedUpdates.java:386–396

**Commits** · `eb76a889c`, `a7852e477`

- buffered_updates.rs L536 (`crates/lucene-index/src/buffered_updates.rs#L536`) · M62889, M62890

<a id="pindex91-pi91_62891"></a>
## Pi91 62891

Start explicit constructor at one and issue consecutive generations on push or reservation.

Derived Default differs. Writer constructs with new.

**Compared paths** · buffered_updates.rs:573–606 vs BufferedUpdatesStream.java:55–85

**Commits** · `eb76a889c`, `1d507eb51`

- buffered_updates.rs L573 (`crates/lucene-index/src/buffered_updates.rs#L573`) · M62891, M62892, M62893

<a id="pindex91-pi91_62894"></a>
## Pi91 62894

Borrow pending slice, check nonempty or transfer whole vector.

Ownership transfer preserves ordering without copying packet bodies.

**Compared paths** · buffered_updates.rs:610–628 vs BufferedUpdatesStream.java:101–113

**Commits** · `eb76a889c`, `1d507eb51`

- buffered_updates.rs L610 (`crates/lucene-index/src/buffered_updates.rs#L610`) · M62894, M62895, M62896

<a id="pindex91-pi91_62897"></a>
## Pi91 62897

Restore failed packets ahead of arrivals by appending arrivals to old vector.

Recovery may move descriptors. No generation reassignment.

**Compared paths** · buffered_updates.rs:633–636 vs BufferedUpdatesStream.java:67–108

**Commits** · `eb76a889c`, `1d507eb51`

- buffered_updates.rs L633 (`crates/lucene-index/src/buffered_updates.rs#L633`) · M62897

<a id="pindex91-pi91_62898"></a>
## Pi91 62898

Drop packets but retain generation because Rust rollback permits reuse of restored segments.

Java resets counter when writer lifecycle allows.

**Compared paths** · buffered_updates.rs:657–659 vs BufferedUpdatesStream.java:101–105

**Commits** · `eb76a889c`, `1d507eb51`

- buffered_updates.rs L657 (`crates/lucene-index/src/buffered_updates.rs#L657`) · M62898

<a id="pindex91-pi91_62899"></a>
## Pi91 62899

Default delegates to explicit first sequence, global and private buffers, parked vector and zero byte counter.

Java shares queue nodes through delete slices.

**Compared paths** · buffered_updates.rs:688–702 vs DocumentsWriterDeleteQueue.java:65–116

**Commits** · `10f34d5e2`

- buffered_updates.rs L688 (`crates/lucene-index/src/buffered_updates.rs#L688`) · M62899, M62900

