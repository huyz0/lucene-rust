# Repeating, term and unordered intervals

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries19-relative-state"></a>
## Relative state

Align second only if behind, record document equality, expose first bounds and gaps, add both match costs.

Document cost from first alone.

**Compared paths** · RelativeIterator.java:58–81 and intervals/iterators.rs:1971–1976,1996–2004,2047–2051

**Commits** · `e6a886daa`

- RelativeIterator.java L58 (`java/queries/src/java/org/apache/lucene/queries/intervals/RelativeIterator.java#L58`) · M33468, M33469, M33470, M33471, M33472

<a id="pqueries19-repeat-source"></a>
## Repeat source

Return sole child unchanged else store count with optional label. One execution cursor and one independent match cursor per copy.

Positive count assumed for factory-produced sources. Rust shares gathered occurrence storage.

**Compared paths** · RepeatingIntervalsSource.java:44–86 and intervals/mod.rs:1215–1235 intervals/iterators.rs:2453–2460 intervals/matches.rs:1044–1053

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L44`) · M33473, M33474, M33475, M33476, M33477

<a id="pqueries19-repeat-meta"></a>
## Repeat meta

Child extent and no pull-up, equality depends on source and multiplicity, display repeats label text separated by commas.

Java visits child once. EX179 covers missing visitor.

**Compared paths** · RepeatingIntervalsSource.java:88–126 and intervals/mod.rs:341–352,495–510,577,697

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L88 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L88`) · M33478, M33479, M33480, M33481, M33482, M33483

<a id="pqueries19-repeat-cache"></a>
## Repeat cache

Cache two endpoints per interval in circular window. Fill on first call then replace oldest and rotate. Return oldest start and newest end or exhaustion.

O(copies) initialization, one child step per subsequent window.

**Compared paths** · RepeatingIntervalsSource.java:137–153,170–199 and intervals/iterators.rs:1755–1791,1808–1822,1838–1855

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L137 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L137`) · M33484, M33485, M33486, M33489, M33490

<a id="pqueries19-repeat-gaps"></a>
## Repeat gaps

Sum start minus end plus one over ring using wrapping arithmetic. Subtract from outer extent for gaps.

Compare to match adapter using opposite endpoint order.

**Compared paths** · RepeatingIntervalsSource.java:155–168 and intervals/iterators.rs:1823–1837

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L155 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L155`) · M33487, M33488

<a id="pqueries19-repeat-move"></a>
## Repeat move

Clear started and exhausted flags and fill cache with minus one before next or advance. Delegate costs.

Reset work proportional to count even for skipped docs.

**Compared paths** · RepeatingIntervalsSource.java:201–228 and intervals/iterators.rs:1786–1807,1855–1859

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L201 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L201`) · M33491, M33492, M33493, M33494, M33495

<a id="pqueries19-repeat-init"></a>
## Repeat init

Prime last cursor by count steps then preceding cursors by decreasing counts. First next uses cached result. Subsequent moves advance last then others.

For n copies, successful initialization takes n(n+1)/2 child steps in both implementations.

**Compared paths** · RepeatingIntervalsSource.java:236–265 and intervals/matches.rs:666–704

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L236 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L236`) · M33496, M33497, M33498

<a id="pqueries19-repeat-details"></a>
## Repeat details

Read first start and last end positions and offsets. Combine child submatches or singleton replacements as disjunction. Query access unsupported.

Temporary list proportional to copies.

**Compared paths** · RepeatingIntervalsSource.java:267–303 and intervals/matches.rs:705–731

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L267 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L267`) · M33499, M33500, M33501, M33502, M33503, M33504

<a id="pqueries19-repeat-match-width"></a>
## Repeat match width

Sum positive inclusive widths and subtract from enclosing span for gaps.

Visits each copy per width or gap request.

**Compared paths** · RepeatingIntervalsSource.java:305–321 and intervals/matches.rs:732–760

**Commits** · `e6a886daa`

- RepeatingIntervalsSource.java L305 (`java/queries/src/java/org/apache/lucene/queries/intervals/RepeatingIntervalsSource.java#L305`) · M33505, M33506

<a id="pqueries19-term-open"></a>
## Term open

Keep term bytes, require field positions, seek exact and open positional iterator or return absent.

EX164 covers flat singleton versus lazy cursor.

**Compared paths** · TermIntervalsSource.java:44–142 and intervals/mod.rs:773–776 intervals/iterators.rs:811–877

**Commits** · `e6a886daa`, `2e2170b21`, `1561bf12a`

- TermIntervalsSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/intervals/TermIntervalsSource.java#L44`) · M33507, M33508, M33509

<a id="pqueries19-term-move"></a>
## Term move

Track current document and frequency on movement, initial position minus one, exhaustion maximum. Same start and end with zero gaps.

Doc frequency cost, not total occurrence count.

**Compared paths** · TermIntervalsSource.java:72–111,127–135 and intervals/iterators.rs:669–681,758–783

**Commits** · `e6a886daa`, `1561bf12a`

- TermIntervalsSource.java L72 (`java/queries/src/java/org/apache/lucene/queries/intervals/TermIntervalsSource.java#L72`) · M33510, M33511, M33512, M33513, M33514, M33515, M33516, M33519

<a id="pqueries19-term-next"></a>
## Term next

Stop at exhausted frequency. Try inline position then refill or materialized fallback. Same 256 plus seven times average occurrence estimate.

No Java iterator identity suffix in Rust source display.

**Compared paths** · TermIntervalsSource.java:113–125,137–140,287–294 and intervals/iterators.rs:625–633,685–756,788–808

**Commits** · `e6a886daa`, `2e2170b21`, `38b65ce8f`

- TermIntervalsSource.java L113 (`java/queries/src/java/org/apache/lucene/queries/intervals/TermIntervalsSource.java#L113`) · M33517, M33518, M33520, M33538

<a id="pqueries19-term-match-open"></a>
## Term match open

Reject missing positions, bind requested document occurrences and expose leaf TermQuery.

Java requests offsets and streams. Rust collects occurrences before traversal. EX165.

**Compared paths** · TermIntervalsSource.java:144–226 and intervals/matches.rs:858–887,982–1009

**Commits** · `e6a886daa`

- TermIntervalsSource.java L144 (`java/queries/src/java/org/apache/lucene/queries/intervals/TermIntervalsSource.java#L144`) · M33521, M33522

<a id="pqueries19-term-match-read"></a>
## Term match read

One position per next. Report identical endpoints, stored offsets, unit width, zero gaps, no submatches and term query.

Rust can reuse shared occurrence slices.

**Compared paths** · TermIntervalsSource.java:172–224 and intervals/matches.rs:153–222

**Commits** · `e6a886daa`

- TermIntervalsSource.java L172 (`java/queries/src/java/org/apache/lucene/queries/intervals/TermIntervalsSource.java#L172`) · M33523, M33524, M33525, M33526, M33527, M33528, M33529, M33530, M33531

<a id="pqueries19-term-meta"></a>
## Term meta

Compare term bytes, decode display text, extent one and opaque pull-up.

EX179 covers Java consumeTerms versus Rust leaf.

**Compared paths** · TermIntervalsSource.java:228–259 and intervals/mod.rs:326–333,483,567,697

**Commits** · `e6a886daa`

- TermIntervalsSource.java L228 (`java/queries/src/java/org/apache/lucene/queries/intervals/TermIntervalsSource.java#L228`) · M33532, M33533, M33534, M33535, M33536, M33537

<a id="pqueries19-unordered-rewrite"></a>
## Unordered rewrite

Count equal sources in encounter order, turn repeats into one counted child, unwrap singleton and label sole repeat UNORDERED.

Java linked hash map versus Rust vector scan. EX167 for large distinct inputs. Empty ordered and unordered reach EX462 in Rust, confirmed by conjunction. Java ordered fails during construction at OrderedIntervalsSource:52.

**Compared paths** · UnorderedIntervalsSource.java:32–60 and intervals/mod.rs:1033–1059,1215–1235

**Commits** · `e6a886daa`

- UnorderedIntervalsSource.java L32 (`java/queries/src/java/org/apache/lucene/queries/intervals/UnorderedIntervalsSource.java#L32`) · M33539, M33540, M33541

<a id="pqueries19-unordered-meta"></a>
## Unordered meta

Combine children with optional callback, sum minimum extents, lift products and preserve list order in identity and rendering.

Source equality remains order-sensitive despite unordered matching.

**Compared paths** · UnorderedIntervalsSource.java:62–98 and intervals/iterators.rs:1434–1458 intervals/mod.rs:334–338,489,571–573,627

**Commits** · `e6a886daa`

- UnorderedIntervalsSource.java L62 (`java/queries/src/java/org/apache/lucene/queries/intervals/UnorderedIntervalsSource.java#L62`) · M33542, M33543, M33544, M33545, M33546, M33547

