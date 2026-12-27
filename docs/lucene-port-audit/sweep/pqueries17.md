# Minimum matches and multi-term intervals

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries17-pqueries17-msm-hash"></a>
## Pqueries17 msm hash

Both hash the minimum and ordered child sequence. Rust includes the variant and recurses through the children for Boolean clause indexing.

No cross-language hash value contract.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:138–143 and intervals/mod.rs:438–447, query/partial.rs:412–415,489–497

**Commits** · `e6a886daa`, `3f59e1f06`

- MinimumShouldMatchIntervalsSource.java L138 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L138`) · M33308

<a id="pqueries17-pqueries17-msm-heaps"></a>
## Pqueries17 msm heaps

Both create a document disjunction and two interval heaps. Proximity orders by earliest start then greatest end, background by earliest end then greatest start. Each uses the non-strict secondary tie check. Rust heaps hold indices into the child vector.

Storage scales with the number of children and the requested minimum.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:170–199 and intervals/iterators.rs:910–922,1590–1613

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L170 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L170`) · M33309, M33310, M33311

<a id="pqueries17-pqueries17-msm-state"></a>
## Pqueries17 msm state

Both expose stored start, end and slop in constant time without advancing the children.

These fields refer to the last minimized interval when positioned.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:201–214 and intervals/iterators.rs:1676–1684

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L201 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L201`) · M33312, M33313, M33314

<a id="pqueries17-pqueries17-msm-next"></a>
## Pqueries17 msm next

Both advance heads tied at the previous start, then minimize by exchanging proximity and background entries while the right edge holds. The callback runs before recording outer width less participating widths. Each candidate scans the selected heap plus logarithmic exchanges.

The tie loop reinserts only a still-live popped child. Rust explicitly handles absent heap entries.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:216–258 and intervals/iterators.rs:1685–1743

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L216 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L216`) · M33315

<a id="pqueries17-pqueries17-msm-current"></a>
## Pqueries17 msm current

Both expose the saved lead then proximity entries whose end does not exceed the recorded end. Java clears its working list while Rust returns an owned vector of indices.

Work scales with proximity size.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:260–271 and intervals/iterators.rs:1643–1656

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L260 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L260`) · M33316

<a id="pqueries17-pqueries17-msm-reset"></a>
## Pqueries17 msm reset

Both clear the two heaps, read the first interval on each participating child and transfer up to the requested minimum into proximity while tracking the greatest end. Both reset public endpoints to minus one.

Heap work depends on the number present in this document.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:273–300 and intervals/iterators.rs:1615–1641

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L273 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L273`) · M33317, M33318

<a id="pqueries17-pqueries17-msm-docs"></a>
## Pqueries17 msm docs

Both delegate current document and cost to the disjunction and reset intervals after next or advance. The sum of child match costs is cached on construction.

Document approximation does not require the full positional minimum.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:302–329 and intervals/iterators.rs:379–395,511–546,1596–1605,1660–1675,1744–1746

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L302 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L302`) · M33319, M33320, M33321, M33322, M33323

<a id="pqueries17-pqueries17-msm-replay"></a>
## Pqueries17 msm replay

The first next returns an already confirmed interval. Further calls advance the underlying minimum iterator and position accessors read its endpoints. Rust indexes shared caching wrappers by child in place of Java's lookup map.

An initial advance and interval check precede wrapper construction.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:338–362 and intervals/matches.rs:761–783,1176–1207

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L338 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L338`) · M33324, M33325, M33326, M33327

<a id="pqueries17-pqueries17-msm-offset"></a>
## Pqueries17 msm offset

Both scan current contributors separately for each offset, folding the minimum start from maximum integer and maximum end from zero. Rust indexes cached children for each returned slot.

Offsets depend on indexing options and cached child results.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:364–382 and intervals/matches.rs:784–797, intervals/iterators.rs:1645–1656

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L364 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L364`) · M33328, M33329

<a id="pqueries17-pqueries17-msm-shape"></a>
## Pqueries17 msm shape

Both delegate gap and width reads to the same minimizing iterator without recomputing from submatches.

Width and gaps remain distinct.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:384–392 and intervals/matches.rs:817–822

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L384 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L384`) · M33330, M33331

<a id="pqueries17-pqueries17-msm-details"></a>
## Pqueries17 msm details

Each collects current children, substituting the cached match when no deeper matches exist, and builds a disjunction. Java returns null for the parent query while Rust passes the enclosing shared clause.

Collection and disjunction work depend on the active contributors and nesting.

**Compared paths** · MinimumShouldMatchIntervalsSource.java:394–408 and intervals/matches.rs:798–816

**Commits** · `e6a886daa`

- MinimumShouldMatchIntervalsSource.java L394 (`java/queries/src/java/org/apache/lucene/queries/intervals/MinimumShouldMatchIntervalsSource.java#L394`) · M33332, M33333

<a id="pqueries17-pqueries17-multi-constructor"></a>
## Pqueries17 multi constructor

Both reject maximum expansions above the clause limit and store a label. Java holds the compiled automaton, Rust stores a typed pattern and builds a field-specific source.

Rust takes usize and checks a constant limit.

**Compared paths** · MultiTermIntervalsSource.java:43–55 and intervals/mod.rs:145–178,834–850

**Commits** · `e6a886daa`

- MultiTermIntervalsSource.java L43 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L43`) · M33334

<a id="pqueries17-pqueries17-multi-intervals"></a>
## Pqueries17 multi intervals

Both return no iterator for an empty expansion, check the incremented count when adding children and disjoin the survivors. Rust bounds the collected term states at one beyond the limit, Java opens postings during enumeration.

The cap applies per field and leaf. Retained bytes depend on term lengths.

**Compared paths** · MultiTermIntervalsSource.java:57–82 and intervals/iterators.rs:2530–2559, exec/extended.rs:2405–2415

**Commits** · `e6a886daa`, `15bddfec0`

- MultiTermIntervalsSource.java L57 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L57`) · M33335

<a id="pqueries17-pqueries17-multi-matches"></a>
## Pqueries17 multi matches

Both enumerate terms and count only matches in the target document, comparing the prior count with the cap. Rust streams through visit_terms and saves matching occurrences for replay, then disjoins term matches.

A small number of accepted terms does not bound the number probed.

**Compared paths** · MultiTermIntervalsSource.java:84–155 and intervals/matches.rs:888–921,1007–1020

**Commits** · `e6a886daa`, `15bddfec0`

- MultiTermIntervalsSource.java L84 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L84`) · M33336

<a id="pqueries17-pqueries17-multi-shape"></a>
## Pqueries17 multi shape

Both report zero gaps and width one for each match in constant time.

These are expanded term matches.

**Compared paths** · MultiTermIntervalsSource.java:110–118 and intervals/matches.rs:253–258

**Commits** · `e6a886daa`

- MultiTermIntervalsSource.java L110 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L110`) · M33337, M33338

<a id="pqueries17-pqueries17-multi-cursor"></a>
## Pqueries17 multi cursor

Both delegate iteration and both position and offset endpoints to the active disjunction cursor.

Delegation adds no second positional scan.

**Compared paths** · MultiTermIntervalsSource.java:120–143 and intervals/matches.rs:231–246

**Commits** · `e6a886daa`

- MultiTermIntervalsSource.java L120 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L120`) · M33339, M33340, M33341, M33342, M33343

<a id="pqueries17-pqueries17-multi-query"></a>
## Pqueries17 multi query

Submatches delegate directly. Java returns the current query reference while Rust wraps a clone of the current clause in an Arc.

Rust clone cost depends on term bytes.

**Compared paths** · MultiTermIntervalsSource.java:145–153 and intervals/matches.rs:247–252

**Commits** · `e6a886daa`

- MultiTermIntervalsSource.java L145 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L145`) · M33344, M33345

<a id="pqueries17-pqueries17-multi-visit"></a>
## Pqueries17 multi visit

Java passes an interval query and field to the automaton visitor. Rust routes the enclosing extended query through the generic leaf callback.

Visitor behavior only.

**Compared paths** · MultiTermIntervalsSource.java:157–160 and query_visitor.rs:509–513,585

**Commits** · `e6a886daa`

- MultiTermIntervalsSource.java L157 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L157`) · M33346

<a id="pqueries17-pqueries17-multi-extent"></a>
## Pqueries17 multi extent

Both return extent one and one source for pull-up. Rust owns its returned source while Java keeps a reference.

No term enumeration during pull-up.

**Compared paths** · MultiTermIntervalsSource.java:162–170 and intervals/mod.rs:567–569,699

**Commits** · `e6a886daa`

- MultiTermIntervalsSource.java L162 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L162`) · M33347, M33348

<a id="pqueries17-pqueries17-multi-identity"></a>
## Pqueries17 multi identity

Both compare and hash expansion limit, label and matcher and display MultiTerm with the label. Rust distinguishes pattern kinds and binary automaton mode. Java compares compiled automata.

Text rendering alone does not encode all equality inputs.

**Compared paths** · MultiTermIntervalsSource.java:172–190 and intervals/mod.rs:110–142,448–459,549, query/partial.rs:498–515

**Commits** · `e6a886daa`, `3f59e1f06`

- MultiTermIntervalsSource.java L172 (`java/queries/src/java/org/apache/lucene/queries/intervals/MultiTermIntervalsSource.java#L172`) · M33349, M33350, M33351

<a id="pqueries17-pqueries17-none"></a>
## Pqueries17 none

Both hold a reason, yield no intervals or matches, return zero minimum extent and stay a singleton when pulled up. Java has an empty source visitor. Rust visits the outer query as a leaf.

No term access is needed.

**Compared paths** · NoMatchIntervalsSource.java:30–56 and intervals/mod.rs:570,699,1200–1202, intervals/iterators.rs:2478, intervals/matches.rs:1021, query_visitor.rs:585

**Commits** · `e6a886daa`

- NoMatchIntervalsSource.java L30 (`java/queries/src/java/org/apache/lucene/queries/intervals/NoMatchIntervalsSource.java#L30`) · M33352, M33353, M33354, M33355, M33356, M33357

<a id="pqueries17-pqueries17-none-identity"></a>
## Pqueries17 none identity

Both compare and hash the reason within the same variant and render it inside NOMATCH. Work scales with reason length.

This describes source identity only.

**Compared paths** · NoMatchIntervalsSource.java:58–74 and intervals/mod.rs:395,529, query/partial.rs:467

**Commits** · `e6a886daa`, `3f59e1f06`

- NoMatchIntervalsSource.java L58 (`java/queries/src/java/org/apache/lucene/queries/intervals/NoMatchIntervalsSource.java#L58`) · M33358, M33359, M33360

<a id="pqueries17-pqueries17-negative-overlap"></a>
## Pqueries17 negative overlap

Both store ordered operands and preserve this source as a singleton during pull-up. Rust selects the non-overlap variant of a shared relative iterator with the same two cursors.

An absent subtrahend leaves the minuend alone.

**Compared paths** · NonOverlappingIntervalsSource.java:27–39,60–62 and intervals/mod.rs:699,1080–1088, intervals/iterators.rs:2501–2510,2682–2700

**Commits** · `e6a886daa`

- NonOverlappingIntervalsSource.java L27 (`java/queries/src/java/org/apache/lucene/queries/intervals/NonOverlappingIntervalsSource.java#L27`) · M33361, M33362, M33363, M33367

<a id="pqueries17-pqueries17-negative-overlap-id"></a>
## Pqueries17 negative overlap id

Both compare, hash and display minuend before subtrahend with source-specific equality and NON_OVERLAPPING rendering.

Recursive work depends on operand trees.

**Compared paths** · NonOverlappingIntervalsSource.java:41–56 and intervals/mod.rs:429–437,541–544, query/partial.rs:482–488

**Commits** · `e6a886daa`, `3f59e1f06`

- NonOverlappingIntervalsSource.java L41 (`java/queries/src/java/org/apache/lucene/queries/intervals/NonOverlappingIntervalsSource.java#L41`) · M33364, M33365, M33366

<a id="pqueries17-pqueries17-negative-overlap-next"></a>
## Pqueries17 negative overlap next

Both skip B while it ends before A starts, emit A if B starts after A ends and disable further filtering after B exhausts. Both cursors move forward.

Touching inclusive endpoints count as overlap.

**Compared paths** · NonOverlappingIntervalsSource.java:64–81 and intervals/iterators.rs:2005–2011,2033–2047

**Commits** · `e6a886daa`

- NonOverlappingIntervalsSource.java L64 (`java/queries/src/java/org/apache/lucene/queries/intervals/NonOverlappingIntervalsSource.java#L64`) · M33368

<a id="pqueries17-pqueries17-not-contained-by"></a>
## Pqueries17 not contained by

Both pull up the big operand, create differences against the small operand and disjoin them. Rust clones the small subtree per branch and chooses the shared relative iterator. Each built difference stays a singleton.

Construction cost varies with branch count and small operand size.

**Compared paths** · NotContainedByIntervalsSource.java:27–44,65–67 and intervals/mod.rs:699,1139–1148, intervals/iterators.rs:2491–2500,2682–2700

**Commits** · `e6a886daa`

- NotContainedByIntervalsSource.java L27 (`java/queries/src/java/org/apache/lucene/queries/intervals/NotContainedByIntervalsSource.java#L27`) · M33369, M33370, M33371, M33372, M33376

<a id="pqueries17-pqueries17-not-contained-by-id"></a>
## Pqueries17 not contained by id

Both hash and compare ordered children and render NOT_CONTAINED_BY with the minuend first.

Recursive source identity only.

**Compared paths** · NotContainedByIntervalsSource.java:46–61 and intervals/mod.rs:408–417,437,536–539, query/partial.rs:474–488

**Commits** · `e6a886daa`, `3f59e1f06`

- NotContainedByIntervalsSource.java L46 (`java/queries/src/java/org/apache/lucene/queries/intervals/NotContainedByIntervalsSource.java#L46`) · M33373, M33374, M33375

<a id="pqueries17-pqueries17-not-contained-by-next"></a>
## Pqueries17 not contained by next

Both advance B while its end precedes A's end and accept A when it starts before B or B exhausts. Both consume positions monotonically.

Exhaustion here returns A without clearing the B positioning flag.

**Compared paths** · NotContainedByIntervalsSource.java:69–85 and intervals/iterators.rs:2005–2011,2023–2032

**Commits** · `e6a886daa`

- NotContainedByIntervalsSource.java L69 (`java/queries/src/java/org/apache/lucene/queries/intervals/NotContainedByIntervalsSource.java#L69`) · M33377

<a id="pqueries17-pqueries17-not-containing"></a>
## Pqueries17 not containing

Both pull up the minuend and disjoin differences, each subsequently treated as a singleton. Rust clones the subtrahend into each branch and dispatches a relative iterator.

Construction scales with branch count and subtrahend size.

**Compared paths** · NotContainingIntervalsSource.java:27–44,65–67 and intervals/mod.rs:699,1117–1127, intervals/iterators.rs:2487–2490,2682–2700

**Commits** · `e6a886daa`

- NotContainingIntervalsSource.java L27 (`java/queries/src/java/org/apache/lucene/queries/intervals/NotContainingIntervalsSource.java#L27`) · M33378, M33379, M33380, M33381, M33385

<a id="pqueries17-pqueries17-not-containing-id"></a>
## Pqueries17 not containing id

Both compare and hash ordered operands and render NOT_CONTAINING with the minuend first.

Recursive source identity only.

**Compared paths** · NotContainingIntervalsSource.java:46–61 and intervals/mod.rs:398–407,437,532–535, query/partial.rs:470–488

**Commits** · `e6a886daa`, `3f59e1f06`

- NotContainingIntervalsSource.java L46 (`java/queries/src/java/org/apache/lucene/queries/intervals/NotContainingIntervalsSource.java#L46`) · M33382, M33383, M33384

<a id="pqueries17-pqueries17-not-containing-next"></a>
## Pqueries17 not containing next

Both advance B while both its endpoints precede A's corresponding endpoints. Both return A when B starts beyond A's end and pass through A after B exhausts.

Exact strict inequalities matter for overlapping unequal widths.

**Compared paths** · NotContainingIntervalsSource.java:69–86 and intervals/iterators.rs:2005–2022

**Commits** · `e6a886daa`

- NotContainingIntervalsSource.java L69 (`java/queries/src/java/org/apache/lucene/queries/intervals/NotContainingIntervalsSource.java#L69`) · M33386

<a id="pqueries17-pqueries17-offset"></a>
## Pqueries17 offset

Both retain one reference source with a before flag. Rust boxes the source and constructs the offset as part of before or after.

Constructor only. Position transformation is separate.

**Compared paths** · OffsetIntervalsSource.java:37–40 and intervals/mod.rs:1181–1197, intervals/iterators.rs:2135–2146

**Commits** · `e6a886daa`

- OffsetIntervalsSource.java L37 (`java/queries/src/java/org/apache/lucene/queries/intervals/OffsetIntervalsSource.java#L37`) · M33387

