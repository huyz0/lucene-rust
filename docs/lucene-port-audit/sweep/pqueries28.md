# Span containment and term cursors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries28-within-build"></a>
## Within build

Construct ordered big and little pair and render SpanWithin.

EX482 covers absent fields. Rust prints children without Java caller field context.

**Compared paths** · SpanWithinQuery.java:36–43 and spans/mod.rs:2077–2086,2312–2319,2409

**Commits** · `4f1a01cc0`

- SpanWithinQuery.java L36 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWithinQuery.java#L36`) · M34065, M34066

<a id="pqueries28-within-weight"></a>
## Within weight

Combine terms from both children. No spans when either operand is absent.

Java explicitly requires two cacheable weights. No separate cache decision on the Rust variant.

**Compared paths** · SpanWithinQuery.java:45–73,135–138 and spans/mod.rs:1680–1691,1856–1859

**Commits** · `4f1a01cc0`

- SpanWithinQuery.java L45 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWithinQuery.java#L45`) · M34067, M34068, M34072

<a id="pqueries28-within-match"></a>
## Within match

Advance little then seek a covering big end. Check start inclusively and reuse first match. Emit little bounds but collect both contributors.

EX492 covers decreasing ends. Cursors only advance forward and avoid storing the full product.

**Compared paths** · SpanWithinQuery.java:79–131 and spans/mod.rs:912–953,968–1023

**Commits** · `4f1a01cc0`

- SpanWithinQuery.java L79 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanWithinQuery.java#L79`) · M34069, M34070, M34071

<a id="pqueries28-span-position-contract"></a>
## Span position contract

Expose successive starts, current endpoints, scoring width and leaf collection through trait.

Abstract interface only. Ownership ties current posting access to mutable cursor.

**Compared paths** · Spans.java:39–71 and spans/mod.rs:55–95

**Commits** · `4f1a01cc0`

- Spans.java L39 (`java/queries/src/java/org/apache/lucene/queries/spans/Spans.java#L39`) · M34073, M34074, M34075, M34076, M34077

<a id="pqueries28-span-phase-contract"></a>
## Span phase contract

Two-phase boolean and match cost replace nullable iterator and separate positions estimate. Term leaf reports false.

No general class-name and cursor-state display on the trait.

**Compared paths** · Spans.java:80–102 and spans/mod.rs:55–95,307–335

**Commits** · `4f1a01cc0`

- Spans.java L80 (`java/queries/src/java/org/apache/lucene/queries/spans/Spans.java#L80`) · M34078, M34079, M34080

<a id="pqueries28-span-score-hooks"></a>
## Span score hooks

Default no-op document and position hooks with error propagation for current spans.

Concrete payload collectors can override.

**Compared paths** · Spans.java:105–108 and spans/mod.rs:88–106,1914–1923

**Commits** · `4f1a01cc0`

- Spans.java L105 (`java/queries/src/java/org/apache/lucene/queries/spans/Spans.java#L105`) · M34081, M34082

<a id="pqueries28-term-state"></a>
## Term state

Initialize sentinels. Delegate document advance and reset count, frequency and position. Invalidate cached occurrences and positions.

EX498 covers repeated lookups on opening. Reset retains buffers for reuse.

**Compared paths** · TermSpans.java:39–76 and spans/mod.rs:217–255,307–325,402–422

**Commits** · `4f1a01cc0`

- TermSpans.java L39 (`java/queries/src/java/org/apache/lucene/queries/spans/TermSpans.java#L39`) · M34083, M34084, M34085, M34086

<a id="pqueries28-term-position"></a>
## Term position

Stop at frequency, report current start and zero scoring width. Try fast position before slow lazy or flat paths unless payloads stream.

EX164 and EX496 cover materialization. The fast path avoids additional dispatch for buffered positions.

**Compared paths** · TermSpans.java:78–96,105–108 and spans/mod.rs:257–278,336–366

**Commits** · `1561bf12a`, `38b65ce8f`

- TermSpans.java L78 (`java/queries/src/java/org/apache/lucene/queries/spans/TermSpans.java#L78`) · M34087, M34088, M34090

<a id="pqueries28-term-cost"></a>
## Term cost

Use document frequency as posting cost and a separate expected position work estimate.

Estimate uses aggregate occurrence counts rather than particular document lengths.

**Compared paths** · TermSpans.java:110–113,120–123 and spans/mod.rs:322–334,399–402,420–421

**Commits** · `4f1a01cc0`

- TermSpans.java L110 (`java/queries/src/java/org/apache/lucene/queries/spans/TermSpans.java#L110`) · M34091, M34093

<a id="pqueries28-term-collector"></a>
## Term collector

Pass mutable leaf and position to collector with term and current occurrence access.

No direct raw postings getter or equivalent cursor display. EX490 covers missing-payload fallback.

**Compared paths** · TermSpans.java:115–118,125–139 and spans/mod.rs:281–304,367–371

**Commits** · `4f1a01cc0`, `f68e9613f`

- TermSpans.java L115 (`java/queries/src/java/org/apache/lucene/queries/spans/TermSpans.java#L115`) · M34092, M34094, M34095

