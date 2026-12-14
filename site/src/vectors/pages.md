# Pages, permissions and groups

A page split into ten chunks can fill all ten search results. For a knowledge base, the goal is to return distinct pages the user can read. Start with a [filtered vector query](workloads.md) and group the matching chunks by page.

Index each chunk with stable page and tenant IDs, a vector, visibility and allowed group IDs. Use keyword fields for identifiers. Derive the tenant and groups from the authenticated request on a trusted service. Enforce document access independently of client-supplied query JSON.

```json
{"size":4,"query":{"knn":{"emb":{
  "vector":[1,0,0],"k":2,"group_by":"page","group_size":2,
  "filter":{"bool":{
    "filter":[{"term":{"tenant":"a"}}],
    "should":[{"term":{"visibility":"public"}},{"terms":{"allowed_groups":["engineering"]}}],
    "minimum_should_match":1
  }}
}}}}
```

This request assumes three dimensions and the extra keyword fields. A tenant must match and at least one visibility rule must pass. Without `minimum_should_match`, a required filter can leave the should clauses optional. Use a page ID with doc values. Two groups of up to two chunks let the client show more than one passage without letting one long page consume every slot.

## Test the distribution

For a 90% open, 10% protected collection, test users with no groups, one group and many groups. Vary access lists from 10 to 100 entries. Verify zero forbidden hits and compare against the exact **permitted** page ranking. Change a permission and repeat after refresh. Test an identical page ID in a different tenant.

The planner can scan a selective subset exactly. A broad public filter may still need ANN. If all requests carry tenant IDs, [sort by tenant](../guides/partitions.md) and test `index.knn.ivf.partition_min_vectors`. Compare unfiltered latency before enabling partition clustering. [Grouped benchmark](../reference/benchmarks/knn-grouped.md).
