# Search the sample index

Find guides with the phrase “blue river” for tenant `east` in the [three lab documents](indexing.md). The title determines which words must occur together. The tenant determines which matching documents the user should see. Finally, sort by latency to put the fastest result first.

![Analyse → Match → Collect](../img/flow-search.svg)

```http
GET /manual-lab/_search
{"query":{"bool":{"must":[{"match_phrase":{"title":"blue river"}}],
  "filter":[{"term":{"tenant":"east"}}]}},"sort":[{"latency":"asc"}]}
```

Expect IDs 1 and 3 in that order. Replace the phrase with `{"match":{"title":"river"}}` and keep the tenant filter. You should still get 1 and 3. Now remove the filter. Document 2 joins the results because its title contains “river” and the search now includes tenant `west`.

## Choose the clause by intent

| Intent | Clause | Common surprise |
|---|---|---|
| Match analysed text | `match` | Query analysis changes the input terms |
| Require adjacent tokens | `match_phrase` | The field needs positions |
| Match a literal identifier | `term` on keyword | Case and normalisation must agree |
| Restrict a number | `range` | `lt` excludes the boundary, `lte` includes it |
| Require alternatives | `bool.should` | Set `minimum_should_match` explicitly when combining with filters |

[Follow scoring](scoring.md), [try a prefix and a range](patterns.md), [inspect a slow fetch](fetch.md) or check the [native execution matrix](../reference/accelerated-queries.md).
