# Search the sample index

![Analyse → Match → Collect](../img/flow-search.svg)

Use the [three lab documents](indexing.md). Ask for blue river as a phrase, restricted to tenant east.

```http
GET /manual-lab/_search
{"query":{"bool":{"must":[{"match_phrase":{"title":"blue river"}}],
  "filter":[{"term":{"tenant":"east"}}]}},"sort":[{"latency":"asc"}]}
```

Expect IDs 1 and 3 in that order. Remove the filter and replace the phrase with `{"match":{"title":"river"}}`. The result now includes document 2. This separates token matching from tenant selection.

## Choose the clause by intent

| Intent | Clause | Common surprise |
|---|---|---|
| Match analysed text | `match` | Query analysis changes the input terms |
| Require adjacent tokens | `match_phrase` | The field needs positions |
| Match a literal identifier | `term` on keyword | Case and normalisation must agree |
| Restrict a number | `range` | `lt` excludes the boundary, `lte` includes it |
| Require alternatives | `bool.should` | Set `minimum_should_match` explicitly when combining with filters |

[Follow scoring](scoring.md), [inspect a slow fetch](fetch.md) or check the [native execution matrix](../reference/accelerated-queries.md).
