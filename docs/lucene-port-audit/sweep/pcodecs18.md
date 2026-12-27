# Bloom filter routing and realtime vector fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs18-bloom-policy"></a>
## Bloom policy

Factory can decline fields and defaults to half saturation resizing. Default assumes maxDoc unique terms, FPP 0.1023 and drops above 0.9 saturation.

Rust returns fallible creation and contextual store errors.

**Compared paths** · BloomFilterFactory.java:30–58 DefaultBloomFilterFactory.java:27–43 and lucene-codecs/src/bloom/mod.rs:100–146

**Commits** · `ec3e83ae8`

- mod.rs L100 (`crates/lucene-codecs/src/bloom/mod.rs#L100`) · M51627, M51628, M51629, M51630, M51631, M51632

<a id="pcodecs18-bloom-format"></a>
## Bloom format

Default has no writer delegate. Constructors pair supplied format and optional policy, exposing name and display.

Writer type restricts delegate family.

**Compared paths** · BloomFilteringPostingsFormat.java:93–140 and lucene-codecs/src/bloom/mod.rs:159–193,296–305

**Commits** · `ec3e83ae8`

- mod.rs L159 (`crates/lucene-codecs/src/bloom/mod.rs#L159`) · M51633, M51634, M51635, M51636, M51637, M51640

<a id="pcodecs18-bloom-write"></a>
## Bloom write

Delegate first, acquire filter on first term, add nonempty postings, remove saturated filters and serialize downsized sets with footer.

Rust sorts retained entries by field number and requires Lucene104. Holds initial filters through collection.

**Compared paths** · BloomFilteringPostingsFormat.java:412–518 and lucene-codecs/src/bloom/mod.rs:208–291

**Commits** · `ec3e83ae8`

- mod.rs L208 (`crates/lucene-codecs/src/bloom/mod.rs#L208`) · M51638, M51639

<a id="pcodecs18-bloom-open"></a>
## Bloom open

Check header and delegate, rewrite cloned per-field attributes for BlockTree open, map filters by name and check consumed footer. Standalone helper checks physical end.

Java looks up delegate dynamically. Separate footer helper cannot verify parse position.

**Compared paths** · BloomFilteringPostingsFormat.java:147–184 and lucene-codecs/src/bloom/mod.rs:336–401,528–534

**Commits** · `ec3e83ae8`

- mod.rs L336 (`crates/lucene-codecs/src/bloom/mod.rs#L336`) · M51641, M51659

<a id="pcodecs18-bloom-fields"></a>
## Bloom fields

Forward field iteration and size to dictionary. Bind optional filter by name. Display reports filtered count.

Display count may be lower than total fields.

**Compared paths** · BloomFilteringPostingsFormat.java:189–236,398–406 and lucene-codecs/src/bloom/mod.rs:404–469

**Commits** · `ec3e83ae8`

- mod.rs L404 (`crates/lucene-codecs/src/bloom/mod.rs#L404`) · M51642, M51643, M51644, M51645, M51646, M51647, M51648, M51649, M51650

<a id="pcodecs18-bloom-seek"></a>
## Bloom seek

Negative exact lookup returns early, maybe and absent filter delegate. Iterator and field statistics use dictionary unchanged.

Rust exposes filter on exact helper, iterator itself is raw.

**Compared paths** · BloomFilteringPostingsFormat.java:233–287,333–348 and lucene-codecs/src/bloom/mod.rs:476–519

**Commits** · `ec3e83ae8`

- mod.rs L476 (`crates/lucene-codecs/src/bloom/mod.rs#L476`) · M51651, M51652, M51653, M51654, M51655, M51656, M51657, M51658

<a id="pcodecs18-bloom-fixture-test"></a>
## Bloom fixture test

200 unique IDs plus tag field. Verify reopened stats, all hits, 2000 misses with rejection count above 1000, first iterator entry and footer.

Local format round trip.

**Compared paths** · BloomFilteringPostingsFormat.java:147–205,333–338 and lucene-codecs/src/bloom/tests.rs:17–134

**Commits** · `ec3e83ae8`

- tests.rs L17 (`crates/lucene-codecs/src/bloom/tests.rs#L17`) · M51660, M51661, M51662, M51663, M51664, M51665, M51666, M51667, M51668, M51669

<a id="pcodecs18-bloom-policy-test"></a>
## Bloom policy test

Custom tag-only policy suppresses resizing and leaves ID fallback. Default high occupancy case drops ID while retaining tag.

Checks presence and direct lookup.

**Compared paths** · BloomFilteringPostingsFormat.java:447–459,478–518 and lucene-codecs/src/bloom/tests.rs:140–196

**Commits** · `ec3e83ae8`

- tests.rs L140 (`crates/lucene-codecs/src/bloom/tests.rs#L140`) · M51670, M51671, M51672, M51673, M51674

<a id="pcodecs18-bloom-format-test"></a>
## Bloom format test

Missing delegate, Completion104, unknown field and empty input errors. Check display and configured minimum block size.

Rust constrained delegate API.

**Compared paths** · BloomFilteringPostingsFormat.java:93–140 and lucene-codecs/src/bloom/tests.rs:199–241

**Commits** · `ec3e83ae8`

- tests.rs L199 (`crates/lucene-codecs/src/bloom/tests.rs#L199`) · M51675, M51676

<a id="pcodecs18-bloom-footer-test"></a>
## Bloom footer test

Reframe with valid footer to isolate unknown format, unknown field and extra byte. Check changed body, suffix mismatch and no filters.

Empty filter map still exposes terms.

**Compared paths** · BloomFilteringPostingsFormat.java:157–178 and lucene-codecs/src/bloom/tests.rs:244–299

**Commits** · `ec3e83ae8`

- tests.rs L244 (`crates/lucene-codecs/src/bloom/tests.rs#L244`) · M51677, M51678

<a id="pcodecs18-bloom-cap-test"></a>
## Bloom cap test

Maximum memory request clamps to mask 2^30 minus one. High false positive tolerance retains at least one probe.

Checks Rust backport.

**Compared paths** · FuzzySet.java:121–146 and lucene-codecs/src/bloom/tests.rs:302–312

**Commits** · `9f565b464`

- tests.rs L302 (`crates/lucene-codecs/src/bloom/tests.rs#L302`) · M51679

<a id="pcodecs18-lists-oracle-test"></a>
## Lists oracle test

Generate noisy normalized clusters, train means, rank centroids by dot then ID, assign above threshold. Exact oracle sorts all accepted vectors by score then doubled doc ID.

Rust realtime IVF extension. Java exact search only a behavioral analogue.

**Compared paths** · AbstractKnnVectorQuery.java:356–408 and lucene-codecs/src/buffer_lists/tests.rs:8–116

**Commits** · `da2f79d08`

- tests.rs L8 (`crates/lucene-codecs/src/buffer_lists/tests.rs#L8`) · M51680, M51681, M51682, M51683, M51684, M51685, M51686, M51687, M51688, M51689

<a id="pcodecs18-lists-recall-test"></a>
## Lists recall test

One scheduled worker routes 20000 rows, checks outlier limit and aggregate 47 query recall. Separate partial assignment checks exact tail and reader count cutoff.

Deterministic queries repeat indexed rows. Snapshot check is sequential.

**Compared paths** · AbstractKnnVectorQuery.java:250–297 and lucene-codecs/src/buffer_lists/tests.rs:121–174

**Commits** · `da2f79d08`

- tests.rs L121 (`crates/lucene-codecs/src/buffer_lists/tests.rs#L121`) · M51690, M51691

<a id="pcodecs18-lists-filter-test"></a>
## Lists filter test

Compare filtered output to complete sort for 100 accepted and six clusters outside query cluster. Check target at k 1,10,40.

Java chooses exact or approximate by cost. Specific widening heuristic Rust only.

**Compared paths** · AbstractKnnVectorQuery.java:265–297 and lucene-codecs/src/buffer_lists/tests.rs:179–255

**Commits** · `59eff8bd0`

- tests.rs L179 (`crates/lucene-codecs/src/buffer_lists/tests.rs#L179`) · M51692, M51693, M51694

<a id="pcodecs18-lists-retire-test"></a>
## Lists retire test

Wrong type and width refused. Retired buffer remains searchable without assigning. Interrupted assignment simulated by panic under lock leaves exact tail accessible.

Rust lifecycle only. Does not simulate concurrent publication.

**Compared paths** · AbstractKnnVectorQuery.java:356–408 and lucene-codecs/src/buffer_lists/tests.rs:258–318

**Commits** · `8d85cb797`

- tests.rs L258 (`crates/lucene-codecs/src/buffer_lists/tests.rs#L258`) · M51695, M51696

