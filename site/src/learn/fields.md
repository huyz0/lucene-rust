# From input to index files

The [sample index](indexing.md) lets you find a guide by title and sort the hits by latency. Finding a word means looking up which documents contain it. Sorting reverses the lookup direction, starting with a document and reading its value.

![Text field → Postings → Query. Numeric field → Doc values → Collector](../img/flow-fields.svg)

Take document 1. With the default text analysis, “Blue river guide” yields the terms blue, river and guide. A keyword such as east stays one value. Use the field's analyzer to see the exact token stream before debugging scoring.

```http
POST /manual-lab/_analyze
{"field":"title","text":"Blue river guide"}
```

| Access pattern | Representation | Example |
|---|---|---|
| Term to documents | Dictionary and postings | Find documents containing river |
| Numeric range to documents | Indexed points | Find latency below 30 |
| Document to column value | Doc values | Sort by latency or group by tenant |
| Document to original content | Stored source when enabled | Display the title |

A phrase query additionally needs positions. A text field and a keyword field with the same input answer different questions. For titles that need both full text and sorting, choose a keyword subfield at mapping time. Adding a subfield later does not populate existing documents automatically.

The [disk access guide](../guides/disk-based-search.md) follows the bytes read by a term search through fetch. Use [columnar encoding](columns.md) for repeated numeric analytics.

To see how the lists of matching documents affect rank, [explain a BM25 score](scoring.md).
