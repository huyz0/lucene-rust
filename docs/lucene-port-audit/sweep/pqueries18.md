# Ordered, overlapping and payload-filtered intervals

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries18-offset-start"></a>
## Offset start

Propagate missing child. Preceding clamps start minus one at zero. Following adds one to end, handling initial minus one, overflow and reserved maximum.

Integer boundary handling matches Java.

**Compared paths** · OffsetIntervalsSource.java:42–84 and intervals/iterators.rs:2135–2186,2472–2476

**Commits** · `e6a886daa`

- OffsetIntervalsSource.java L42 (`java/queries/src/java/org/apache/lucene/queries/intervals/OffsetIntervalsSource.java#L42`) · M33388, M33389, M33390, M33391

<a id="pqueries18-offset-forward"></a>
## Offset forward

End equals shifted start, no gaps. Advance underlying interval before reading shift. Delegate document navigation and both costs.

Constant extra state.

**Compared paths** · OffsetIntervalsSource.java:90–133 and intervals/iterators.rs:2135–2202

**Commits** · `e6a886daa`

- OffsetIntervalsSource.java L90 (`java/queries/src/java/org/apache/lucene/queries/intervals/OffsetIntervalsSource.java#L90`) · M33392, M33393, M33394, M33395, M33396, M33397, M33398, M33399, M33400

<a id="pqueries18-offset-metadata"></a>
## Offset metadata

Shift wrapped matches while retaining child metadata. Extent one, opaque to pull-up. Compare direction and source, render PRECEDING or FOLLOWING.

Java visits child as MUST. See EX179.

**Compared paths** · OffsetIntervalsSource.java:136–181 and intervals/matches.rs:1078–1084 intervals/mod.rs:375–385,521–527,567,697

**Commits** · `e6a886daa`

- OffsetIntervalsSource.java L136 (`java/queries/src/java/org/apache/lucene/queries/intervals/OffsetIntervalsSource.java#L136`) · M33401, M33402, M33403, M33404, M33405, M33406, M33407

<a id="pqueries18-ordered-build"></a>
## Ordered build

Collapse consecutive equal runs to repeating sources and label a sole run ORDERED. Return singleton directly. Rust specializes term and mixed disjunction children.

Rust clones each run representative. Empty input takes separate path.

**Compared paths** · OrderedIntervalsSource.java:29–66 and intervals/mod.rs:1000–1032,1215–1234 intervals/iterators.rs:1313–1335,2229–2255

**Commits** · `e6a886daa`, `f68e9613f`, `2f17d2e7f`

- OrderedIntervalsSource.java L29 (`java/queries/src/java/org/apache/lucene/queries/intervals/OrderedIntervalsSource.java#L29`) · M33408, M33409, M33410, M33411

<a id="pqueries18-ordered-key"></a>
## Ordered key

Sum child extents in wrapping arithmetic, expand combinations on pull-up and preserve list order in equality and rendering.

EX167 covers expansion costs.

**Compared paths** · OrderedIntervalsSource.java:68–99 and intervals/mod.rs:334–338,488,571–573,626,724–755

**Commits** · `e6a886daa`

- OrderedIntervalsSource.java L68 (`java/queries/src/java/org/apache/lucene/queries/intervals/OrderedIntervalsSource.java#L68`) · M33412, M33413, M33414, M33415, M33416

<a id="pqueries18-ordered-state"></a>
## Ordered state

Prime first child on reset, index one, clear bounds and slop to minus one. Read stored values.

Cost of first position depends on child.

**Compared paths** · OrderedIntervalsSource.java:107–120,183–193 and intervals/iterators.rs:1221–1248,1313–1335

**Commits** · `e6a886daa`

- OrderedIntervalsSource.java L107 (`java/queries/src/java/org/apache/lucene/queries/intervals/OrderedIntervalsSource.java#L107`) · M33417, M33418, M33419, M33421, M33422

<a id="pqueries18-ordered-minimize"></a>
## Ordered minimize

Keep advancing each child until strictly past previous end. Reuse valid suffix when minimizing. Compute inclusive span minus widths, invoke callback and retry from first while bounded by last start.

EX463 covers repeated match caching. Slop recomputation visits all children per candidate.

**Compared paths** · OrderedIntervalsSource.java:122–181 and intervals/iterators.rs:1249–1309 intervals/matches.rs:1147–1169

**Commits** · `e6a886daa`, `f68e9613f`

- OrderedIntervalsSource.java L122 (`java/queries/src/java/org/apache/lucene/queries/intervals/OrderedIntervalsSource.java#L122`) · M33420

<a id="pqueries18-overlap"></a>
## Overlap

Prime reference on shared document. Advance while reference ends before candidate starts. Accept if reference starts no later than candidate end.

Exhaustion clears reference flag.

**Compared paths** · OverlappingIntervalsSource.java:31–63 and intervals/mod.rs:1091–1098 intervals/iterators.rs:1476–1502,1529–1546

**Commits** · `e6a886daa`

- OverlappingIntervalsSource.java L31 (`java/queries/src/java/org/apache/lucene/queries/intervals/OverlappingIntervalsSource.java#L31`) · M33423, M33424, M33425

<a id="pqueries18-overlap-match"></a>
## Overlap match

Filter using both inputs but expose only first child in match details.

Temporary pair clones like EX464.

**Compared paths** · OverlappingIntervalsSource.java:65–71 and intervals/matches.rs:1130–1146

**Commits** · `e6a886daa`

- OverlappingIntervalsSource.java L65 (`java/queries/src/java/org/apache/lucene/queries/intervals/OverlappingIntervalsSource.java#L65`) · M33426

<a id="pqueries18-overlap-meta"></a>
## Overlap meta

Use first extent. Pull up both operands through Cartesian expansion. Compare ordered operands, display OVERLAPPING.

Owned source cloning and product guard apply.

**Compared paths** · OverlappingIntervalsSource.java:73–100 and intervals/mod.rs:420–437,540,595,688–698

**Commits** · `e6a886daa`

- OverlappingIntervalsSource.java L73 (`java/queries/src/java/org/apache/lucene/queries/intervals/OverlappingIntervalsSource.java#L73`) · M33427, M33428, M33429, M33430, M33431

<a id="pqueries18-payload-open"></a>
## Payload open

Require positions then payload support before term seek. Return absent for missing field or term. Open position cursor and attach predicate.

Lazy payload streaming when supported, fallback reads document occurrences.

**Compared paths** · PayloadFilteredTermIntervalsSource.java:40–148 and intervals/mod.rs:778–788 intervals/iterators.rs:811–860,2410–2429

**Commits** · `e6a886daa`, `2e2170b21`, `1561bf12a`

- PayloadFilteredTermIntervalsSource.java L40 (`java/queries/src/java/org/apache/lucene/queries/intervals/PayloadFilteredTermIntervalsSource.java#L40`) · M33432, M33433, M33434

<a id="pqueries18-payload-doc"></a>
## Payload doc

Reset remaining frequency and initial position after movement, expose one position as both bounds with zero gaps.

Cost from doc frequency independent of acceptance rate.

**Compared paths** · PayloadFilteredTermIntervalsSource.java:75–114,133–141 and intervals/iterators.rs:669–681,758–783

**Commits** · `e6a886daa`, `1561bf12a`

- PayloadFilteredTermIntervalsSource.java L75 (`java/queries/src/java/org/apache/lucene/queries/intervals/PayloadFilteredTermIntervalsSource.java#L75`) · M33435, M33436, M33437, M33438, M33439, M33440, M33441, M33444

<a id="pqueries18-payload-step"></a>
## Payload step

Decrement remaining count, test each payload and return first passing position or exhaustion. Match estimate uses expected occurrences times seven plus 256.

EX164 extension confirmed by conjunction. Uncached count on one binary document with one million 128-byte payloads, first accepted, holds 4 MB positions and 128 MB payload bytes plus Position records. exec/span.rs:283–290 and codecs/postings.rs:1942–49 gather all before testing. Java streams blocks.

**Compared paths** · PayloadFilteredTermIntervalsSource.java:116–131,143–146 and intervals/iterators.rs:625–633,685–756,788–808

**Commits** · `e6a886daa`, `2e2170b21`, `38b65ce8f`, `1561bf12a`

- PayloadFilteredTermIntervalsSource.java L116 (`java/queries/src/java/org/apache/lucene/queries/intervals/PayloadFilteredTermIntervalsSource.java#L116`) · M33442, M33443, M33445

<a id="pqueries18-payload-inspect"></a>
## Payload inspect

Gather positions for exact document then attach predicate to shared occurrence array. Java opens ALL postings directly.

EX165 and EX166 cover eager gather and memo key. Java consumes term in visitor, see EX179.

**Compared paths** · PayloadFilteredTermIntervalsSource.java:150–244 and intervals/matches.rs:858–887,982–1008

**Commits** · `e6a886daa`

- PayloadFilteredTermIntervalsSource.java L150 (`java/queries/src/java/org/apache/lucene/queries/intervals/PayloadFilteredTermIntervalsSource.java#L150`) · M33446, M33447, M33448

<a id="pqueries18-payload-detail"></a>
## Payload detail

Advance until accepted, unit width, zero gaps, use occurrence position and offsets. No submatches and reject query access.

Empty payload converted to absent.

**Compared paths** · PayloadFilteredTermIntervalsSource.java:188–242 and intervals/matches.rs:153–222

**Commits** · `e6a886daa`

- PayloadFilteredTermIntervalsSource.java L188 (`java/queries/src/java/org/apache/lucene/queries/intervals/PayloadFilteredTermIntervalsSource.java#L188`) · M33449, M33450, M33451, M33452, M33453, M33454, M33455, M33456, M33457

<a id="pqueries18-payload-meta"></a>
## Payload meta

Extent one and opaque pull-up. Compare raw term only. Display PAYLOAD_FILTERED and decoded term.

Predicate omitted from identity in both engines.

**Compared paths** · PayloadFilteredTermIntervalsSource.java:246–272 and intervals/mod.rs:330–333,484–486,567–569,697

**Commits** · `e6a886daa`

- PayloadFilteredTermIntervalsSource.java L246 (`java/queries/src/java/org/apache/lucene/queries/intervals/PayloadFilteredTermIntervalsSource.java#L246`) · M33458, M33459, M33460, M33461, M33462

<a id="pqueries18-relative-doc"></a>
## Relative doc

Left cursor supplies document, movement and cost. Align right after each move.

No positional scan required for initial alignment.

**Compared paths** · RelativeIterator.java:29–56 and intervals/iterators.rs:1952–1996

**Commits** · `e6a886daa`

- RelativeIterator.java L29 (`java/queries/src/java/org/apache/lucene/queries/intervals/RelativeIterator.java#L29`) · M33463, M33464, M33465, M33466, M33467

