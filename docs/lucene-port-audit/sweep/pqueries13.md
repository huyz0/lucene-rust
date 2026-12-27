# Interval containment and disjunction queues

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries13-contained"></a>
## Contained

Report small extent, split big alternatives, preserve small then big comparison and display.

Enum replaces typed Java list equality.

**Compared paths** · ContainedByIntervalsSource.java:77–102 and intervals/mod.rs:396–437,531,594,684–687

**Commits** · `e6a886daa`

- ContainedByIntervalsSource.java L77 (`java/queries/src/java/org/apache/lucene/queries/intervals/ContainedByIntervalsSource.java#L77`) · M32988, M32989, M32990, M32991, M32992

<a id="pqueries13-containing"></a>
## Containing

Pull up big alternatives and report big minimum extent.

EX167 extension confirmed by disjunction. For 512 distinct two-term blocks as big and 128 distinct 1024-byte terms in small OR, cloning small retains 64 MiB of term bytes. Java shares small by reference. Construction only.

**Compared paths** · ContainingIntervalsSource.java:31–39,68–76 and intervals/mod.rs:593,680–683,704–722,1130–1136

**Commits** · `e6a886daa`

- ContainingIntervalsSource.java L31 (`java/queries/src/java/org/apache/lucene/queries/intervals/ContainingIntervalsSource.java#L31`) · M32993, M32994, M32997, M32998

<a id="pqueries13-containing-match"></a>
## Containing match

Advance small while both endpoints precede big and return big start on inclusive containment.

Monotone cursor pair.

**Compared paths** · ContainingIntervalsSource.java:41–66 and intervals/iterators.rs:1500–1517,2269,2480

**Commits** · `e6a886daa`

- ContainingIntervalsSource.java L41 (`java/queries/src/java/org/apache/lucene/queries/intervals/ContainingIntervalsSource.java#L41`) · M32995, M32996

<a id="pqueries13-containing-key"></a>
## Containing key

Same ordered operands and label.

Structural equality without Java hash method.

**Compared paths** · ContainingIntervalsSource.java:78–93 and intervals/mod.rs:396–437,530

**Commits** · `e6a886daa`

- ContainingIntervalsSource.java L78 (`java/queries/src/java/org/apache/lucene/queries/intervals/ContainingIntervalsSource.java#L78`) · M32999, M33000, M33001

<a id="pqueries13-diff-init"></a>
## Diff init

Missing minuend stops, absent right returns left. Otherwise dispatch relative kind.

Right aligned on doc movement.

**Compared paths** · DifferenceIntervalsSource.java:30–49 and intervals/iterators.rs:1944–1977,2487–2516,2684–2700

**Commits** · `e6a886daa`

- DifferenceIntervalsSource.java L30 (`java/queries/src/java/org/apache/lucene/queries/intervals/DifferenceIntervalsSource.java#L30`) · M33002, M33003, M33004

<a id="pqueries13-diff-matches"></a>
## Diff matches

Short circuit absent sides and wrap both for comparison with left metadata.

See EX165.

**Compared paths** · DifferenceIntervalsSource.java:51–65 and intervals/matches.rs:1287–1306

**Commits** · `e6a886daa`

- DifferenceIntervalsSource.java L51 (`java/queries/src/java/org/apache/lucene/queries/intervals/DifferenceIntervalsSource.java#L51`) · M33005

<a id="pqueries13-diff-meta"></a>
## Diff meta

Minuend extent. Java visits required and prohibited children separately.

Rust query_visitor.rs:585 generic leaf. See EX179.

**Compared paths** · DifferenceIntervalsSource.java:67–77 and intervals/mod.rs:596–598

**Commits** · `e6a886daa`, `2e0ed42ae`

- DifferenceIntervalsSource.java L67 (`java/queries/src/java/org/apache/lucene/queries/intervals/DifferenceIntervalsSource.java#L67`) · M33006, M33007

<a id="pqueries13-heap-layout"></a>
## Heap layout

Same zero-based child indexes, checked parent, minimum at root.

Parallel doc and index vectors replace objects.

**Compared paths** · DisiPriorityQueue.java:32–58 and intervals/iterators.rs:358–404

**Commits** · `e6a886daa`

- DisiPriorityQueue.java L32 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisiPriorityQueue.java#L32`) · M33008, M33009, M33010, M33011, M33012, M33013

<a id="pqueries13-heap-list"></a>
## Heap list

Prepend equal-document nodes in traversal order. Reuse list, shortcut one or two children.

Storage scales with fanout.

**Compared paths** · DisiPriorityQueue.java:61–95 and intervals/iterators.rs:401–461,940–958

**Commits** · `e6a886daa`, `f68e9613f`

- DisiPriorityQueue.java L61 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisiPriorityQueue.java#L61`) · M33014, M33015, M33016

<a id="pqueries13-heap-update"></a>
## Heap update

Append and sift up. Advance root in place then sift down choosing left on equality. Sum costs during initialization.

Retain exhausted children. Standalone pop and replacement unnecessary here. Separate position heap supports removal.

**Compared paths** · DisiPriorityQueue.java:97–165 and intervals/iterators.rs:376–398,462–547,248–350

**Commits** · `e6a886daa`

- DisiPriorityQueue.java L97 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisiPriorityQueue.java#L97`) · M33017, M33018, M33019, M33020, M33021, M33022, M33023

<a id="pqueries13-disi-state"></a>
## Disi state

Replace wrappers with child indexes, initial doc minus one, wrapping sum of costs and root minimum.

Match cost sums document costs as float.

**Compared paths** · DisiWrapper.java:35–42 and DisjunctionDISIApproximation.java:33–50 and intervals/iterators.rs:358–404,925–939

**Commits** · `e6a886daa`, `1561bf12a`

- DisiWrapper.java L35 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisiWrapper.java#L35`) · M33024
- DisjunctionDISIApproximation.java L33 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionDISIApproximation.java#L33`) · M33025, M33026, M33027

<a id="pqueries13-disi-step"></a>
## Disi step

Move tied roots until doc changes or advance until minimum meets target.

Logarithmic heap repair per child. Legal iterator calls assumed.

**Compared paths** · DisjunctionDISIApproximation.java:52–73 and intervals/iterators.rs:512–547

**Commits** · `e6a886daa`

- DisjunctionDISIApproximation.java L52 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionDISIApproximation.java#L52`) · M33028, M33029

<a id="pqueries13-or-build"></a>
## Or build

Flatten exposed disjunctions, drop duplicates and unwrap singleton. Rust preserves insertion order in one pass.

EX167 covers linear duplicate probes versus Java HashSet.

**Compared paths** · DisjunctionIntervalsSource.java:42–67 and intervals/mod.rs:815–834,1237–1250

**Commits** · `e6a886daa`

- DisjunctionIntervalsSource.java L42 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L42`) · M33030, M33031, M33032

<a id="pqueries13-or-open"></a>
## Or open

Skip absent children. Return none if empty. Wrap document matches and align to target. Term-only disjunction uses static dispatch.

Generic path still boxes children.

**Compared paths** · DisjunctionIntervalsSource.java:69–104 and intervals/iterators.rs:2435–2452,2564–2577 intervals/matches.rs:1023–1042

**Commits** · `e6a886daa`, `1561bf12a`, `f68e9613f`

- DisjunctionIntervalsSource.java L69 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L69`) · M33033, M33034

<a id="pqueries13-or-meta"></a>
## Or meta

Ignore pull-up flag for set equality, sort rendered children for display.

Rust mutual membership checks can be quadratic. See EX167.

**Compared paths** · DisjunctionIntervalsSource.java:106–125 and intervals/mod.rs:320–341,490–494

**Commits** · `e6a886daa`

- DisjunctionIntervalsSource.java L106 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L106`) · M33035, M33036, M33037

<a id="pqueries13-or-plan"></a>
## Or plan

Minimum child extent, expose all children if enabled else singleton self.

Java SHOULD visitor versus generic Rust leaf. EX179.

**Compared paths** · DisjunctionIntervalsSource.java:127–151 and intervals/mod.rs:574–576,618–624

**Commits** · `e6a886daa`, `2e0ed42ae`

- DisjunctionIntervalsSource.java L127 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L127`) · M33038, M33039, M33040

<a id="pqueries13-or-position"></a>
## Or position

Use second heap by ascending end then descending start. Sum child document costs as f32. Delegate active bounds and gaps.

Equal end favors later start despite Rust comment.

**Compared paths** · DisjunctionIntervalsSource.java:163–202 and intervals/iterators.rs:893–939,994–1016

**Commits** · `e6a886daa`

- DisjunctionIntervalsSource.java L163 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L163`) · M33041, M33042, M33043, M33044, M33045, M33046

<a id="pqueries13-or-reset"></a>
## Or reset

Advance document heap and mark empty. Rust postpones seeding first positions until interval request, avoiding reset work on skipped documents. Current sub index available directly instead of Java linear scan.

Position read failures can surface later. No measured speedup.

**Compared paths** · DisjunctionIntervalsSource.java:204–221,250–272 and intervals/iterators.rs:939–995,1017–1022

**Commits** · `e6a886daa`, `f68e9613f`

- DisjunctionIntervalsSource.java L204 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L204`) · M33047, M33048, M33051, M33052, M33053, M33054

<a id="pqueries13-or-next"></a>
## Or next

Advance current top, then discard each further interval containing the prior result. Rust skips heap removal and reinsertion for sole remaining child.

Assumes valid start and end bounds.

**Compared paths** · DisjunctionIntervalsSource.java:223–248 and intervals/iterators.rs:1017–1060

**Commits** · `e6a886daa`, `fe1398d96`

- DisjunctionIntervalsSource.java L223 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L223`) · M33049, M33050

<a id="pqueries13-or-state"></a>
## Or state

Enum replaces sentinel iterator objects. Empty bounds minus one and exhausted bounds maximum. Document movement stays on outer iterator.

Java unsupported sentinel calls have no direct public equivalents. Rust inactive gaps return zero.

**Compared paths** · DisjunctionIntervalsSource.java:278–345 and intervals/iterators.rs:881–888,972–1028

**Commits** · `e6a886daa`

- DisjunctionIntervalsSource.java L278 (`java/queries/src/java/org/apache/lucene/queries/intervals/DisjunctionIntervalsSource.java#L278`) · M33055, M33056, M33057, M33058, M33059, M33060, M33061, M33062, M33063, M33064, M33065, M33066, M33067

