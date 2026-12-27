# Regular expression execution and scalar vector files

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs66-pc66_55420"></a>
## Pc66 55420

Match whole term by continuation with one million node steps. Java builds an automaton.

Budget exhaustion becomes rejection. Compiled dictionary path differs.

**Compared paths** · regexp.rs:391–405 vs RegexpQuery.java:176–193

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L391 (`crates/lucene-codecs/src/regexp.rs#L391`) · M55420

<a id="pcodecs66-pc66_55421"></a>
## Pc66 55421

Binary search dead prefix with UTF-8 rounding and fresh budget per probe.

Rounding to current upper bound can stop early.

**Compared paths** · regexp.rs:426–466 vs AutomatonTermsEnum.java:206–232

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L426 (`crates/lucene-codecs/src/regexp.rs#L426`) · M55421, M55422

<a id="pcodecs66-pc66_55423"></a>
## Pc66 55423

Allocate start state, construct byte NFA and determinize. Optional execution runs DFA directly.

None differs from a negative match. Dictionary can use lazy compilation.

**Compared paths** · regexp.rs:473–501 vs RegexpQuery.java:176–193

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L473 (`crates/lucene-codecs/src/regexp.rs#L473`) · M55423, M55424, M55425

<a id="pcodecs66-pc66_55426"></a>
## Pc66 55426

OnceLock memoizes optional Arc. Shared cache promotes vector entries and evicts oldest within count and byte budgets.

Build outside lock permits duplication. Key and accounting issues EX939 and EX933.

**Compared paths** · regexp.rs:503–539 vs RegexpQuery.java:176–193

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L503 (`crates/lucene-codecs/src/regexp.rs#L503`) · M55426

<a id="pcodecs66-pc66_55427"></a>
## Pc66 55427

Collect distinct mandatory grams or longest run for Rust filtering.

Literal expansion precedes deduplication.

**Compared paths** · regexp.rs:548–567 vs Operations.java:1149–1213

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L548 (`crates/lucene-codecs/src/regexp.rs#L548`) · M55427, M55428

<a id="pcodecs66-pc66_55429"></a>
## Pc66 55429

Fold into fresh tree with tagged key. Prefix collects leading fixed bytes. FromStr delegates to default parser.

Prefix need not be maximal. Case folding is separate from syntax.

**Compared paths** · regexp.rs:574–611 vs RegExp.java:705–732

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L574 (`crates/lucene-codecs/src/regexp.rs#L574`) · M55429, M55430, M55431

<a id="pcodecs66-pc66_55432"></a>
## Pc66 55432

Encode Unicode to byte paths, epsilon branch, copy mandatory and optional repetitions or loop. Intersections determinize both operands then embed a product.

Product can exceed limits before lazy traversal.

**Compared paths** · regexp.rs:618–712 vs RegExp.java:660–754

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L618 (`crates/lucene-codecs/src/regexp.rs#L618`) · M55432, M55433

<a id="pcodecs66-pc66_55434"></a>
## Pc66 55434

Fixed-width digit paths or leading zero loop with separate zero case and ten positive digit bands.

Java pads bounds and constructs interval transitions.

**Compared paths** · regexp.rs:723–768 vs Automata.java:501–548

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L723 (`crates/lucene-codecs/src/regexp.rs#L723`) · M55434

<a id="pcodecs66-pc66_55435"></a>
## Pc66 55435

Extract fixed UTF-8 from literals, concatenation and equal-bound repetition.

Repeated bytes not bounded by automaton state limit.

**Compared paths** · regexp.rs:771–795 vs Automata.java:550–560

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L771 (`crates/lucene-codecs/src/regexp.rs#L771`) · M55435

<a id="pcodecs66-pc66_55436"></a>
## Pc66 55436

Close single-character conversions and explicit groups transitively. Fold strings, singleton ranges and composites recursively.

No multi-character mappings. Equal endpoints lose range syntax.

**Compared paths** · regexp.rs:822–911 vs RegExp.java:705–731,1349–1367

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L822 (`crates/lucene-codecs/src/regexp.rs#L822`) · M55436, M55437, M55438, M55439

<a id="pcodecs66-pc66_55440"></a>
## Pc66 55440

Accumulate mandatory windows or literal runs, flush on uncertainty and descend into required repetition and both intersection operands.

Rust prefilter extension. Alternatives supply no unconditional run.

**Compared paths** · regexp.rs:917–1021 vs Operations.java:1149–1213

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L917 (`crates/lucene-codecs/src/regexp.rs#L917`) · M55440, M55441, M55442, M55443

<a id="pcodecs66-pc66_55444"></a>
## Pc66 55444

Emit UTF-8 until uncertainty. Repeat fixed atom by minimum count and choose longer intersection prefix.

Stops even after fixed count. Java follows shared transitions.

**Compared paths** · regexp.rs:1027–1075 vs Operations.java:1149–1213

**Commits** · `eb76a889c`, `6ab95984d`, `886b61bd4`, `cd0e5770f`, `5a4fa4a58`

- regexp.rs L1027 (`crates/lucene-codecs/src/regexp.rs#L1027`) · M55444

<a id="pcodecs66-pc66_55445"></a>
## Pc66 55445

Validate UTF-8 width, test classes and alternatives with continuation. Intersection retests exactly the consumed slice.

Alternatives share remaining budget.

**Compared paths** · regexp.rs:1082–1162 vs RegExp.java:660–754

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1082 (`crates/lucene-codecs/src/regexp.rs#L1082`) · M55445, M55446

<a id="pcodecs66-pc66_55447"></a>
## Pc66 55447

Consume mandatory copies then try suffix before optional copies. Stop optional branches with no progress.

Ambiguous decompositions revisit suffixes.

**Compared paths** · regexp.rs:1179–1205 vs RegExp.java:682–695

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1179 (`crates/lucene-codecs/src/regexp.rs#L1179`) · M55447

<a id="pcodecs66-pc66_55448"></a>
## Pc66 55448

Scan digits and compare exact width or every variable prefix. Skip leading zeros then evaluate up to ten significant digits in u64.

Prefix attempts spend one step regardless of rescanned digits.

**Compared paths** · regexp.rs:1217–1266 vs Automata.java:501–548

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1217 (`crates/lucene-codecs/src/regexp.rs#L1217`) · M55448, M55449

<a id="pcodecs66-pc66_55450"></a>
## Pc66 55450

Continuation through concatenation and repetition with conservative prefix exhaustion, left intersection and permissive all-digit prefix. Exact concatenation requires remaining nodes.

Viability overestimates possible extensions.

**Compared paths** · regexp.rs:1285–1413 vs AutomatonTermsEnum.java:206–232

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1285 (`crates/lucene-codecs/src/regexp.rs#L1285`) · M55450, M55451, M55452, M55453

<a id="pcodecs66-pc66_55454"></a>
## Pc66 55454

Peek and consume scalar indices and signal end on missing input.

Java advances UTF-16 offsets. See EX941.

**Compared paths** · regexp.rs:1430–1464 vs RegExp.java:1221–1244

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1430 (`crates/lucene-codecs/src/regexp.rs#L1430`) · M55454, M55455, M55456, M55457

<a id="pcodecs66-pc66_55458"></a>
## Pc66 55458

Iterative alternatives and concatenations use vectors. Flag-gated intersections form left-associated binary nodes.

First operand parses before delimiter tests.

**Compared paths** · regexp.rs:1467–1511 vs RegExp.java:1249–1283

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1467 (`crates/lucene-codecs/src/regexp.rs#L1467`) · M55458, M55459, M55460

<a id="pcodecs66-pc66_55461"></a>
## Pc66 55461

Loop over quantifiers and parse ASCII digits into signed int. Missing maximum stays unbounded and descending bounds fail.

Overflow rejection agrees. Error wording can differ.

**Compared paths** · regexp.rs:1520–1601 vs RegExp.java:1285–1311

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1520 (`crates/lucene-codecs/src/regexp.rs#L1520`) · M55461, M55462, M55463

<a id="pcodecs66-pc66_55464"></a>
## Pc66 55464

Require first member, handle escapes and predefined classes, reject reversed ranges. Negation remains one character wide.

Java builds intersection with complement.

**Compared paths** · regexp.rs:1604–1720 vs RegExp.java:1320–1467

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1604 (`crates/lucene-codecs/src/regexp.rs#L1604`) · M55464, M55465, M55466, M55467

<a id="pcodecs66-pc66_55468"></a>
## Pc66 55468

Dispatch quotes, groups, optional operators, provider-free names and intervals. Swap reversed endpoints and retain equal width.

Unicode decimal bounds differ. Named automata rejected before provider stage.

**Compared paths** · regexp.rs:1729–1836 vs RegExp.java:1469–1528

**Commits** · `eb76a889c`, `5a4fa4a58`, `61e3308b4`, `463052801`

- regexp.rs L1729 (`crates/lucene-codecs/src/regexp.rs#L1729`) · M55468, M55469, M55470

<a id="pcodecs66-pc66_55471"></a>
## Pc66 55471

Seeded 40 by 13 values cross five encodings and four similarities on dense and sparse IDs. Check lengths, ordinals, corrective bounds and scorer setup.

Top self hit limited to unsigned byte except maximum inner product. Reconstruction tolerance only checked for unsigned Euclidean.

**Compared paths** · scalar_quantized_vectors/tests.rs:9–119 vs Lucene104ScalarQuantizedVectorsWriter.java:145–218,552–562

**Commits** · `03b6c7c59`, `8f84e60f4`, `8d85cb797`

- tests.rs L9 (`crates/lucene-codecs/src/scalar_quantized_vectors/tests.rs#L9`) · M55471, M55472, M55473

<a id="pcodecs66-pc66_55474"></a>
## Pc66 55474

Scale 60 vectors by varying magnitudes then compare asymmetric cosine search and merge scores within 1e-5 on five pairs and reject zero query.

Two Rust scorers can share assumptions. No independent Java reference scores.

**Compared paths** · scalar_quantized_vectors/tests.rs:126–161 vs Lucene104ScalarQuantizedVectorsWriter.java:429–462

**Commits** · `03b6c7c59`, `8f84e60f4`, `8d85cb797`

- tests.rs L126 (`crates/lucene-codecs/src/scalar_quantized_vectors/tests.rs#L126`) · M55474

<a id="pcodecs66-pc66_55475"></a>
## Pc66 55475

Cover empty field, missing entry, invalid ordinal, target dimension and malformed write shape plus damaged metadata.

Flipping a byte without rebuilding checksum tests rejection but does not isolate parsing.

**Compared paths** · scalar_quantized_vectors/tests.rs:164–217 vs Lucene104ScalarQuantizedVectorsReader.java:112–116,164–204

**Commits** · `03b6c7c59`, `8f84e60f4`, `8d85cb797`

- tests.rs L164 (`crates/lucene-codecs/src/scalar_quantized_vectors/tests.rs#L164`) · M55475

<a id="pcodecs66-pc66_55476"></a>
## Pc66 55476

Two sources of sizes ten and six with and without missing centroids or deletion flags. Verify exact Euclidean means and empty count.

Cosine only checks unit magnitude. Live exclusion has a separate fixture.

**Compared paths** · scalar_quantized_vectors/tests.rs:220–282 vs Lucene104ScalarQuantizedVectorsWriter.java:582–662

**Commits** · `03b6c7c59`, `8f84e60f4`, `8d85cb797`

- tests.rs L220 (`crates/lucene-codecs/src/scalar_quantized_vectors/tests.rs#L220`) · M55476

<a id="pcodecs66-pc66_55477"></a>
## Pc66 55477

Check signed zero and NaN maximum, inner product mapping and four-byte alignment.

Primitive checks alone do not validate score composition.

**Compared paths** · scalar_quantized_vectors/tests.rs:285–296 vs Lucene104ScalarQuantizedVectorsWriter.java:181–190

**Commits** · `03b6c7c59`, `8f84e60f4`, `8d85cb797`

- tests.rs L285 (`crates/lucene-codecs/src/scalar_quantized_vectors/tests.rs#L285`) · M55477

<a id="pcodecs66-pc66_55478"></a>
## Pc66 55478

Generate framed malformed records for dimensions, count, encoding, length, impossible region and truncated centroid. Empty byte entry fails float lookup.

Most cases assert specific message fragments. Wide centroid accepts a generic store error.

**Compared paths** · scalar_quantized_vectors/tests.rs:305–410 vs Lucene104ScalarQuantizedVectorsReader.java:164–204,453–466

**Commits** · `03b6c7c59`, `8f84e60f4`, `8d85cb797`

- tests.rs L305 (`crates/lucene-codecs/src/scalar_quantized_vectors/tests.rs#L305`) · M55478

<a id="pcodecs66-pc66_55479"></a>
## Pc66 55479

Exclude a deleted outlier before averaging. Empty first source followed by malformed vector stride or centroid must fail.

No missing-centroid fallback before malformed input in this test.

**Compared paths** · scalar_quantized_vectors/tests.rs:415–451 vs Lucene104ScalarQuantizedVectorsWriter.java:623–659

**Commits** · `03b6c7c59`, `8f84e60f4`, `8d85cb797`

- tests.rs L415 (`crates/lucene-codecs/src/scalar_quantized_vectors/tests.rs#L415`) · M55479, M55480

<a id="pcodecs66-pc66_55481"></a>
## Pc66 55481

Map four similarity modes, dispatch five code formats, serialize three float bit patterns and integer sum and zero-pad alignment.

Unsigned and seven-bit scratch copied despite unchanged layout. Error helper wraps metadata failures.

**Compared paths** · scalar_quantized_vectors.rs:89–141 vs Lucene104ScalarQuantizedVectorsWriter.java:200–218,552–562

**Commits** · `aa3e879ae`, `aaefff571`, `8f84e60f4`, `d43e2d1d2`

- scalar_quantized_vectors.rs L89 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L89`) · M55481, M55482, M55483, M55484, M55485

<a id="pcodecs66-pc66_55486"></a>
## Pc66 55486

Initialize both headers, check positive dimension and exact flat component count plus strictly increasing bounded IDs.

Raw API receives field numbers separately from schema.

**Compared paths** · scalar_quantized_vectors.rs:196–246 vs Lucene104ScalarQuantizedVectorsWriter.java:94–143

**Commits** · `aa3e879ae`, `aaefff571`, `8f84e60f4`, `d43e2d1d2`

- scalar_quantized_vectors.rs L196 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L196`) · M55486, M55487

<a id="pcodecs66-pc66_55488"></a>
## Pc66 55488

Accumulate cosine-normalized components or raw sums. Save divisors for second pass and normalize cosine center. Quantize copied rows with reusable scratch.

Java normalizes retained rows after raw flush. Rust keeps borrowed input intact. Full output grows across fields.

**Compared paths** · scalar_quantized_vectors.rs:249–334 vs Lucene104ScalarQuantizedVectorsWriter.java:145–218,700–743

**Commits** · `aa3e879ae`, `aaefff571`, `8f84e60f4`, `d43e2d1d2`

- scalar_quantized_vectors.rs L249 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L249`) · M55488

<a id="pcodecs66-pc66_55489"></a>
## Pc66 55489

Check merged shape, derive source centroid and normalize individual cosine vectors into scratch for quantization.

Caller supplies both source and remapped views. Computed count not checked against remapped rows.

**Compared paths** · scalar_quantized_vectors.rs:340–390 vs Lucene104ScalarQuantizedVectorsWriter.java:321–337,533–545

**Commits** · `aa3e879ae`, `aaefff571`, `8f84e60f4`, `d43e2d1d2`

- scalar_quantized_vectors.rs L340 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L340`) · M55489

<a id="pcodecs66-pc66_55490"></a>
## Pc66 55490

Write encoding, similarity, dimension, region, count, optional centroid and SIMD dot product plus ordinal mapping. Consume writer to append sentinel and footers.

Ownership prevents repeat finish. Finite float bit layout matches little endian metadata.

**Compared paths** · scalar_quantized_vectors.rs:393–435 vs Lucene104ScalarQuantizedVectorsWriter.java:274–319

**Commits** · `aa3e879ae`, `aaefff571`, `8f84e60f4`, `d43e2d1d2`

- scalar_quantized_vectors.rs L393 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L393`) · M55490, M55491, M55492

<a id="pcodecs66-pc66_55493"></a>
## Pc66 55493

Weight intact source centroids by count or restart with live raw rows after missing centroid or deletions. Normalize aggregate cosine center.

Rust masks index ordinals. Production constructs them from mapped document liveness. Later sources can bypass stride checks on restart.

**Compared paths** · scalar_quantized_vectors.rs:441–510 vs Lucene104ScalarQuantizedVectorsWriter.java:582–662

**Commits** · `aa3e879ae`, `aaefff571`, `8f84e60f4`, `d43e2d1d2`

- scalar_quantized_vectors.rs L441 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L441`) · M55493

<a id="pcodecs66-pc66_55494"></a>
## Pc66 55494

Verify paired headers and versions then checksum entire files before reading entries to sentinel into vector.

Java validates against field schema and defers full data integrity scan.

**Compared paths** · scalar_quantized_vectors.rs:543–597 vs Lucene104ScalarQuantizedVectorsReader.java:92–116,164–204,428–466

**Commits** · `aa3e879ae`, `3b0b1c71a`

- scalar_quantized_vectors.rs L543 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L543`) · M55494

<a id="pcodecs66-pc66_55495"></a>
## Pc66 55495

Detach data while sharing field vector by Arc. Attach borrowed bytes and linearly search field number.

Public attachment assumes corresponding data. Java shares a field map.

**Compared paths** · scalar_quantized_vectors.rs:602–626 vs Lucene104ScalarQuantizedVectorsReader.java:137–148,215–221

**Commits** · `aa3e879ae`, `3b0b1c71a`

- scalar_quantized_vectors.rs L602 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L602`) · M55495, M55496, M55497, M55498

<a id="pcodecs66-pc66_55499"></a>
## Pc66 55499

Quantized metadata count wins on presence including zero. Raw reader handles absent entries.

Cost includes linear metadata search before fallback.

**Compared paths** · scalar_quantized_vectors.rs:635–644 vs Lucene104ScalarQuantizedVectorsReader.java:388–405

**Commits** · `aa3e879ae`, `3b0b1c71a`

- scalar_quantized_vectors.rs L635 (`crates/lucene-codecs/src/scalar_quantized_vectors.rs#L635`) · M55499

