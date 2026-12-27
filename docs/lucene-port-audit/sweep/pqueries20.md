# Unordered interval heap execution

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries20-unordered-heap"></a>
## Unordered heap

Heap indexes by earliest start then latest end. Prime children until one exhausts. Maintain monotone right edge and expose current bounds and slop.

Storage linear in child count. Reset may stop early.

**Compared paths** · UnorderedIntervalsSource.java:108–140,175–191 and intervals/iterators.rs:916–924,1337–1379,1442–1460

**Commits** · `e6a886daa`

- UnorderedIntervalsSource.java L108 (`java/queries/src/java/org/apache/lucene/queries/intervals/UnorderedIntervalsSource.java#L108`) · M33548, M33549, M33550, M33551, M33552, M33554, M33555

<a id="pqueries20-unordered-next"></a>
## Unordered next

Skip prior starts, require a complete heap, recompute width minus all child widths and cache candidate. Advance earliest while right edge stable.

Heap repair logarithmic per move, but slop visits all children per candidate. Match callbacks can add work as in EX463.

**Compared paths** · UnorderedIntervalsSource.java:142–173 and intervals/iterators.rs:1379–1432

**Commits** · `e6a886daa`

- UnorderedIntervalsSource.java L142 (`java/queries/src/java/org/apache/lucene/queries/intervals/UnorderedIntervalsSource.java#L142`) · M33553

