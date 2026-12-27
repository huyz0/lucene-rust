# Java live values, fusion and scoring

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jlive-jlive-current"></a>
## Jlive current

Java probes current then old maps. Rust uses a mutex for both probes and clones the first present optional entry. A delete marker stops fallback. A full miss releases the lock before acquiring the searcher to invoke the lookup closure.

Expected constant map operations plus any clone and fallback cost. Rust drops the Arc on success or error.

**Compared paths** · LiveFieldValues.java:94–130 and reference_manager.rs:880–885,901–902,945–959

**Commits** · `387fac0d5`

- LiveFieldValues.java L94 (`java/core/src/java/org/apache/lucene/search/LiveFieldValues.java#L94`) · M20525, M20526

<a id="jlive-jlive-fusion-create"></a>
## Jlive fusion create

Both validate alpha in the closed unit interval, aligned finite nonnegative weights summing to one within 0.001 and lengths of paired logit bounds. Java overloads default to alpha 0.5, uniform weighting and softplus. Rust accepts explicit options.

Linear validation. Java clones supplied arrays. Rust takes owned vectors and represents both bounds together.

**Compared paths** · LogOddsFusionQuery.java:75–155 and extended_query.rs:734–799

**Commits** · `b1446c567`

- LogOddsFusionQuery.java L75 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L75`) · M20527, M20528, M20529, M20530

<a id="jlive-jlive-fusion-access"></a>
## Jlive fusion access

Java returns ordered unmodifiable clauses, scalar alpha and a copy of weights when present. Rust exposes the fields of the query, with ordered children also available through children().

Borrowing the Rust vector avoids a per-access weight copy. Public field access does not revalidate changes.

**Compared paths** · LogOddsFusionQuery.java:157–180 and extended_query.rs:270,737–743

**Commits** · `b1446c567`

- LogOddsFusionQuery.java L157 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L157`) · M20531, M20532, M20533, M20534

<a id="jlive-jlive-fusion-weight"></a>
## Jlive fusion weight

Java creates ordered child weights with the outer score mode and boost. Rust dispatches to the fusion builder and passes mode and boost to each surviving clause during leaf construction.

Java retains the weight list across leaves. Rust work depends on each leaf and child scorer.

**Compared paths** · LogOddsFusionQuery.java:188–195,347–351 and exec/extended.rs:206, exec/extended/fusion.rs:253–282

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionQuery.java L188 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L188`) · M20535, M20543

<a id="jlive-jlive-fusion-introspection"></a>
## Jlive fusion introspection

Java visits clauses through a SHOULD subvisitor and combines non-null child Matches. Rust has a separate children accessor. The query visitor and Matches dispatch use their generic extended-query branches for fusion.

Java work includes child visitation and positional payloads. Rust generic hit detection runs through a scorer.

**Compared paths** · LogOddsFusionQuery.java:197–207,418–424 and query_visitor.rs:509–585,733–737, matches.rs:629,665–671,1101–1129, extended_query.rs:270

**Commits** · `b1446c567`, `01ac19e45`, `4f0de322b`

- LogOddsFusionQuery.java L197 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L197`) · M20536, M20545

<a id="jlive-jlive-fusion-suppliers"></a>
## Jlive fusion suppliers

Both scan children and compact active weights and bounds in parallel, with empty and single-scorer shortcuts. Java unboxes lists, caches summed cost on first use and forwards top-level and lead-cost hints. Rust builds active scorers up front with top-level false and passes i64::MAX to DisiApprox.

Space follows the number of active scorers plus query metadata. The effect of lead-cost planning depends on child iterators.

**Compared paths** · LogOddsFusionQuery.java:209–281,468–477 and exec/extended/fusion.rs:180–192,265–299

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionQuery.java L209 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L209`) · M20537, M20538, M20539, M20540, M20550

<a id="jlive-jlive-fusion-cache"></a>
## Jlive fusion cache

Java rejects weights above the Boolean rewrite threshold of 16 before recursively checking children. Rust uses an all-children eligibility check for this variant.

Child checks may short-circuit on a rejection. Eligibility alone does not establish a cache fill.

**Compared paths** · LogOddsFusionQuery.java:283–293 and segment_cacheable.rs:21–22,81–93

**Commits** · `b1446c567`, `2394df213`

- LogOddsFusionQuery.java L283 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L283`) · M20541

<a id="jlive-jlive-fusion-explain"></a>
## Jlive fusion explain

Java evaluates each child explanation and gates matching scores by clause index, retaining matching details on success and misses otherwise. Rust's generic extended explanation path consults execution results.

Java cost includes child explanation trees. A numeric scorer result does not specify the returned detail tree.

**Compared paths** · LogOddsFusionQuery.java:295–344 and explain.rs:661–675, exec/extended.rs:2784–2823

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionQuery.java L295 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L295`) · M20542

<a id="jlive-jlive-fusion-rewrite"></a>
## Jlive fusion rewrite

Both collapse empty and singleton cases and renormalize kept weights for a positive sum. Java recursively rewrites children and uses the validating constructor for changed multi-clause results. Rust selects indices excluding literal MatchNoDocs and builds the filtered struct.

Linear scans plus child rewrites or copies. A zero surviving sum bypasses the division. Leaf-level scorer absence is a separate case.

**Compared paths** · LogOddsFusionQuery.java:353–416 and query.rs:760–770,865–875, exec/extended/fusion.rs:310–350

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionQuery.java L353 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L353`) · M20544

<a id="jlive-jlive-fusion-identity"></a>
## Jlive fusion identity

Java renders clauses in order with alpha and optional weights, comparing a multiset of clauses and ordered numeric arrays. Rust uses ordered clauses as query data and exposes a fusion label in explanation formatting.

Whole-query comparisons and hashing include child and parameter data. Reordering and matching semantics are separate questions.

**Compared paths** · LogOddsFusionQuery.java:426–466 and extended_query.rs:734–743, query/partial.rs:131–141, explain.rs:385–396

**Commits** · `b1446c567`, `3f59e1f06`

- LogOddsFusionQuery.java L426 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionQuery.java#L426`) · M20546, M20547, M20548, M20549

<a id="jlive-jlive-fusion-scale"></a>
## Jlive fusion scale

Both compute the power of total clause count by alpha once per scorer, narrowing to float. Java maps scorer identities to signal indices when weighted. Rust uses indices in the active vector and checks for any two-phase child.

Linear setup in active children. Total clause count includes inactive clauses retained after rewrite.

**Compared paths** · LogOddsFusionScorer.java:78–108 and exec/extended/fusion.rs:285–299

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionScorer.java L78 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionScorer.java#L78`) · M20551

<a id="jlive-jlive-fusion-transforms"></a>
## Jlive fusion transforms

Both clamp probabilities away from zero and one at epsilon 1e-7, compute log odds, split sigmoid by sign and use log1p of the exponential for softplus with an identity branch above 20.

Constant arithmetic per input. Source comparison does not assert identical transcendental rounding across runtimes.

**Compared paths** · LogOddsFusionScorer.java:110–140 and exec/extended/fusion.rs:114–139

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionScorer.java L110 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionScorer.java#L110`) · M20552, M20553, M20554, M20555

<a id="jlive-jlive-fusion-score"></a>
## Jlive fusion score

Matching scorers contribute gated logits. Bounds use clamped normalization for positive ranges and 0.5 otherwise, with softplus when absent. Weighted float products accumulate in double. Uniform sums divide by total clauses before scaling and sigmoid.

Work follows matching scorers after verification. Both use bound index zero for uniform scoring.

**Compared paths** · LogOddsFusionScorer.java:143–177 and exec/extended/fusion.rs:150–169,198–232

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionScorer.java L143 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionScorer.java#L143`) · M20556, M20557

<a id="jlive-jlive-fusion-shallow"></a>
## Jlive fusion shallow

Java uses its score propagator for shallow advancement and competitive thresholds in top-score mode. The Rust scorer supplies scoring and upper bounds while relying on the scorer trait defaults for these operations.

Potential pruning depends on the outer collector and score mode. This comparison does not measure skipped blocks.

**Compared paths** · LogOddsFusionScorer.java:179–185,213–218 and exec/mod.rs:139–157, exec/extended/fusion.rs:180–248

**Commits** · `b1446c567`, `671e4f439`, `a3e670e82`

- LogOddsFusionScorer.java L179 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionScorer.java#L179`) · M20558, M20560

<a id="jlive-jlive-fusion-bound"></a>
## Jlive fusion bound

Both scan active children at or before the upper document, gate their maximum scores using each child index and apply the final weighted or uniform transform.

Linear in active children plus bound calls. Unlike uniform scoring, the bound uses separate indices even without weights. Varying bounds need separate safety analysis.

**Compared paths** · LogOddsFusionScorer.java:187–211 and exec/extended/fusion.rs:233–247

**Commits** · `b1446c567`, `671e4f439`

- LogOddsFusionScorer.java L187 (`java/core/src/java/org/apache/lucene/search/LogOddsFusionScorer.java#L187`) · M20559

<a id="jlive-jlive-long-cursor"></a>
## Jlive long cursor

Both separate positioning by exact document from reading the current signed long. Rust returns Result for both.

Reads presuppose successful positioning. No enumeration is required.

**Compared paths** · LongValues.java:26–33 and values_source.rs:95–99

**Commits** · `b50ad70cb`

- LongValues.java L26 (`java/core/src/java/org/apache/lucene/search/LongValues.java#L26`) · M20561, M20562

<a id="jlive-jlive-long-producer"></a>
## Jlive long producer

Both supply per-leaf values with optional scores and declare score dependence. Rust describes trait objects for Debug and defaults rewrite to no substitution.

Java requires explicit equality and hashing. The Rust long trait does not. Production cost is source-specific.

**Compared paths** · LongValuesSource.java:49–70 and values_source.rs:375–416

**Commits** · `b50ad70cb`, `951494268`

- LongValuesSource.java L49 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L49`) · M20563, M20564, M20565, M20566, M20567, M20568

<a id="jlive-jlive-long-sort-factory"></a>
## Jlive long sort factory

Java overloads build a long sort with reverse flag and explicit or zero missing key. Rust registers a custom comparator by ID using a description and reverse flag.

Rust requires the missing key explicitly. Registration precedes leaf collection.

**Compared paths** · LongValuesSource.java:77–89 and values_source.rs:1959–1971, top_field.rs:396–407

**Commits** · `1b22f4b95`

- LongValuesSource.java L77 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L77`) · M20569, M20570

<a id="jlive-jlive-long-as-double"></a>
## Jlive long as double

Both create wrappers passing scores through, delegating exact advancement and casting signed long to double on demand.

Constant adapter work. Values beyond the exact binary64 integer range may round.

**Compared paths** · LongValuesSource.java:92–118 and values_source.rs:1028–1052,1077–1080

**Commits** · `b50ad70cb`

- LongValuesSource.java L92 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L92`) · M20571, M20572, M20573, M20574, M20575

<a id="jlive-jlive-long-as-double-contract"></a>
## Jlive long as double contract

Both forward score and cache checks, use double(inner) descriptions and wrap a rewritten inner source. Rust also forwards searcher dependence.

Java equality and hash derive from the wrapped producer. Rust represents unchanged rewrite by None.

**Compared paths** · LongValuesSource.java:120–151 and values_source.rs:1053–1075

**Commits** · `b50ad70cb`, `951494268`

- LongValuesSource.java L120 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L120`) · M20576, M20577, M20578, M20579, M20580, M20581

<a id="jlive-jlive-long-field-open"></a>
## Jlive long field open

Both int and long factories use one numeric source. Java opens through DocValues.getNumeric. Rust resolves the field, checks metadata and opens an optional numeric reader.

Absent fields and fields with NONE metadata take separate paths through type checks. Value presence is established on advance.

**Compared paths** · LongValuesSource.java:155–162,240–242,262–266, index/DocValues.java:214–249 and values_source.rs:438–465,850–884

**Commits** · `b50ad70cb`

- LongValuesSource.java L155 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L155`) · M20582, M20583, M20596, M20600

<a id="jlive-jlive-long-constant"></a>
## Jlive long constant

Both store a signed long, expose its value on the source and supply a constant cursor whose advance always succeeds. Rust uses an optional trait getter.

Constant storage per cursor. Liveness is external.

**Compared paths** · LongValuesSource.java:165–195,230–233 and values_source.rs:886–926

**Commits** · `b50ad70cb`, `42b0f900b`

- LongValuesSource.java L165 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L165`) · M20584, M20585, M20586, M20587, M20588, M20595

<a id="jlive-jlive-long-constant-contract"></a>
## Jlive long constant contract

Both describe constant(value), need no score, allow caching and leave the source unchanged on rewrite. Java compares and hashes by long value.

No leaf I/O is required. The Rust adapter advertises a constant through the source trait.

**Compared paths** · LongValuesSource.java:197–228 and values_source.rs:392–404,900–926

**Commits** · `b50ad70cb`, `951494268`

- LongValuesSource.java L197 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L197`) · M20589, M20590, M20591, M20592, M20593, M20594

<a id="jlive-jlive-long-field-contract"></a>
## Jlive long field contract

Field sources use long(field), need no scores and do not substitute on rewrite. Java compares and hashes field names. Rust cache checks accept an absent field or doc-values generation minus one.

A reader lookup error in Rust yields false. This check is separate from opening a numeric column.

**Compared paths** · LongValuesSource.java:244–260,268–281 and values_source.rs:392–404,423–433,865–874

**Commits** · `b50ad70cb`, `951494268`

- LongValuesSource.java L244 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L244`) · M20597, M20598, M20599, M20601, M20602, M20603

<a id="jlive-jlive-long-sort-key"></a>
## Jlive long sort key

Both retain source and missing key, consult producer score needs and mark reverse order with an exclamation point. Java converts a Number to long on mutation. Rust accepts i64 at registration.

Missing values use numeric replacements. Direction belongs to the surrounding sort.

**Compared paths** · LongValuesSource.java:288–315,338–345 and values_source.rs:1670–1711,1909–1914,1959–1971

**Commits** · `1b22f4b95`, `3953a0eba`

- LongValuesSource.java L288 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L288`) · M20604, M20605, M20606, M20607, M20609, M20610

<a id="jlive-jlive-long-sort-rewrite"></a>
## Jlive long sort rewrite

Java calls the producer rewrite and replaces the sort on a changed producer, preserving direction and missing key. Rust consults needs_searcher and needs_scores before materializing eligible values by leaf document base.

The materializing branch advances over maxDoc on each leaf and retains an optional integer per document. Other sources bypass this branch.

**Compared paths** · LongValuesSource.java:317–327 and values_source.rs:1713–1780, top_field.rs:367–383

**Commits** · `3953a0eba`, `1b22f4b95`

- LongValuesSource.java L317 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L317`) · M20608

<a id="jlive-jlive-long-leaf-sort"></a>
## Jlive long leaf sort

Java disables pruning, adapts a holder to numeric doc values and populates it on setScorer. Rust creates a reader-local cursor and optional score cell, setting the score before reading each document.

Each value requires exact positioning, then reading the long or substituting the missing key on this non-materialized path.

**Compared paths** · LongValuesSource.java:347–373 and values_source.rs:1867–1937, top_field.rs:3737–3751

**Commits** · `1b22f4b95`, `3953a0eba`

- LongValuesSource.java L347 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L347`) · M20611, M20612, M20613, M20614

<a id="jlive-jlive-long-from-numeric"></a>
## Jlive long from numeric

Java forwards both operations to NumericDocValues. Rust reads an optional column value and retains the current long on a hit.

No full-column conversion here. Callers must honor false.

**Compared paths** · LongValuesSource.java:376–388 and values_source.rs:438–489

**Commits** · `b50ad70cb`

- LongValuesSource.java L376 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L376`) · M20615, M20616, M20617

<a id="jlive-jlive-long-as-numeric"></a>
## Jlive long as numeric

Java exposes a holder supporting exact position and value only, throwing for docID, nextDoc, advance and cost. Rust compares the two-method long cursor directly.

The comparator uses exact lookups. Neither adapter supplies an iterator over all valued documents.

**Compared paths** · LongValuesSource.java:390–422 and values_source.rs:95–99,1917–1937

**Commits** · `b50ad70cb`, `1b22f4b95`

- LongValuesSource.java L390 (`java/core/src/java/org/apache/lucene/search/LongValuesSource.java#L390`) · M20618, M20619, M20620, M20621, M20622, M20623, M20624

<a id="jlive-jlive-all-identity"></a>
## Jlive all identity

Java offers a singleton and constructor, renders *:* and a weight label, visits a leaf and uses class identity for equality and hash. Rust carries max_doc with visitor and display handling.

Constant-size query. The fallback bound participates in Rust identity.

**Compared paths** · MatchAllDocsQuery.java:33–36,41–44,63–81 and query.rs:518–537, explain.rs:481, query_visitor.rs:597–600

**Commits** · `eb77dae34`, `01ac19e45`, `eb76a889c`

- MatchAllDocsQuery.java L33 (`java/core/src/java/org/apache/lucene/search/MatchAllDocsQuery.java#L33`) · M20625, M20627, M20631, M20632, M20633, M20634

<a id="jlive-jlive-all-weight"></a>
## Jlive all weight

Both support a cacheable constant-score range up to the segment limit. Rust uses the query bound as fallback. Java counts via numDocs and Rust uses the limit or live bitmap cardinality.

Range advancement has constant arithmetic cost. Deletions affect counting and collection through the live mask.

**Compared paths** · MatchAllDocsQuery.java:38–61 and exec/build.rs:343–358, exec/leaf.rs:409–452, lib.rs:2448–2456, segment_cacheable.rs:108–110

**Commits** · `a3e670e82`, `ed0f96664`

- MatchAllDocsQuery.java L38 (`java/core/src/java/org/apache/lucene/search/MatchAllDocsQuery.java#L38`) · M20626, M20628, M20629, M20630

<a id="jlive-jlive-none-identity"></a>
## Jlive none identity

Both allow an empty or explicit reason, render diagnostics and visit a leaf. Java compares class identity and Rust derives equality and hash including the reason string.

The reason affects Rust hashing cost without changing accepted documents.

**Compared paths** · MatchNoDocsQuery.java:39–52,80–98 and query.rs:539–568, explain.rs:482, query_visitor.rs:597–600

**Commits** · `eb77dae34`, `01ac19e45`, `eb76a889c`

- MatchNoDocsQuery.java L39 (`java/core/src/java/org/apache/lucene/search/MatchNoDocsQuery.java#L39`) · M20635, M20636, M20642, M20643, M20644, M20645

<a id="jlive-jlive-none-weight"></a>
## Jlive none weight

Java returns a cacheable weight with no scorer, zero count and reasoned no-match explanation. Rust builds no scorer, resolves an empty result and supplies diagnostics.

No posting lookup or document traversal.

**Compared paths** · MatchNoDocsQuery.java:54–78 and exec/build.rs:360, explain.rs:754, lib.rs:1303, segment_cacheable.rs:108–110

**Commits** · `a3e670e82`, `eb76a889c`

- MatchNoDocsQuery.java L54 (`java/core/src/java/org/apache/lucene/search/MatchNoDocsQuery.java#L54`) · M20637, M20638, M20639, M20640, M20641

<a id="jlive-jlive-matches-fields"></a>
## Jlive matches fields

Both expose fresh iterators for fields with matches and subordinate Matches. Rust uses boxed optional iterators and a vector of borrowed submatch objects.

Field enumeration and submatch vectors may allocate. Positions depend on implementation.

**Compared paths** · Matches.java:39–45 and matches.rs:80–97

**Commits** · `4f0de322b`

- Matches.java L39 (`java/core/src/java/org/apache/lucene/search/Matches.java#L39`) · M20646, M20647

<a id="jlive-jlive-matches-iterator"></a>
## Jlive matches iterator

Both advance one occurrence at a time and expose start and end positions, offsets, optional nested iterator and responsible query. Rust borrows the Clause and defaults nested matches to None.

Unknown positions and offsets use minus one. Buffering is implementation-dependent.

**Compared paths** · MatchesIterator.java:45–94 and matches.rs:55–76,322–345

**Commits** · `4f0de322b`

- MatchesIterator.java L45 (`java/core/src/java/org/apache/lucene/search/MatchesIterator.java#L45`) · M20648, M20649, M20650, M20651, M20652, M20653, M20654

<a id="jlive-jlive-matches-sentinel"></a>
## Jlive matches sentinel

Java's utility holds a sentinel with no field iterator or children. Rust uses free functions and a zero-sized marker identified through the trait.

A matching document without terms is distinct from an absent match. Marker access does not traverse postings.

**Compared paths** · MatchesUtils.java:38–59 and matches.rs:105–123

**Commits** · `4f0de322b`

- MatchesUtils.java L38 (`java/core/src/java/org/apache/lucene/search/MatchesUtils.java#L38`) · M20655, M20656, M20657, M20658

<a id="jlive-jlive-matches-composite"></a>
## Jlive matches composite

Both handle empty input, all markers and a single term-bearing match separately. A composite merges term-bearing field iterators and exposes original submatches. Fields are distinct in first-seen order.

Java streams distinct names. Rust builds a vector with linear contains checks, up to quadratic comparisons for all-distinct fields.

**Compared paths** · MatchesUtils.java:63–103 and matches.rs:161–219

**Commits** · `4f0de322b`

- MatchesUtils.java L63 (`java/core/src/java/org/apache/lucene/search/MatchesUtils.java#L63`) · M20659, M20660, M20661, M20662

<a id="jlive-jlive-matches-single"></a>
## Jlive matches single

Both probe the supplier at construction, return absence on a miss and restrict lookups to one field with no children. Java caches the first iterator. Rust invokes the factory for each matching-field lookup.

Factory cost depends on occurrence production. Invocation counts differ on first access.

**Compared paths** · MatchesUtils.java:106–142 and matches.rs:125–159

**Commits** · `4f0de322b`

- MatchesUtils.java L106 (`java/core/src/java/org/apache/lucene/search/MatchesUtils.java#L106`) · M20663, M20664, M20665, M20666

<a id="jlive-jlive-matches-disjunction"></a>
## Jlive matches disjunction

Java dispatches to subiterator or term-enumeration constructors. Rust handles empty and singleton iterator vectors directly and merges larger inputs. The term route collects matches from expanded terms.

Iterator state depends on active inputs. Term and occurrence storage depend on caller and document.

**Compared paths** · MatchesUtils.java:145–159 and matches.rs:221–230,964–975,994–1024

**Commits** · `4f0de322b`, `17879c70d`

- MatchesUtils.java L145 (`java/core/src/java/org/apache/lucene/search/MatchesUtils.java#L145`) · M20667, M20668

<a id="jlive-jlive-max-accumulator"></a>
## Jlive max accumulator

Both use signed maximum initialized to the minimum long. Java accumulates a packed code and sets a 0x3ff interval. Rust encodes global document and score before relaxed atomic fetch_max and translates a load to a leaf threshold.

Rust polls at pruning decisions. Earlier leaves can win ties and use the preceding float with the inclusive skip rule. No contention measurements.

**Compared paths** · MaxScoreAccumulator.java:24–43 and collector.rs:478–547,919–976

**Commits** · `074781688`

- MaxScoreAccumulator.java L33 (`java/core/src/java/org/apache/lucene/search/MaxScoreAccumulator.java#L33`) · M20680, M20681, M20682

