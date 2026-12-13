# From input to index files

![Text field → Postings → Query. Numeric field → Doc values → Collector](../img/flow-fields.svg)

Consider document 1 from the [lab](indexing.md). With the default text analysis, “Blue river guide” yields the terms blue, river and guide. A keyword such as east stays one value. Use the field's analyzer to see the exact token stream before debugging scoring.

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
