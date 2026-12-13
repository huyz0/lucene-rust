# Trace a feature to its tests

Start with an observable contract such as “what files does a quantized IVF field write?” Find the mapping resolver, follow the format selection through the index writer, then find the reader and the tests that reopen the same segment.

```sh
rg -n 'IVF_QUANTIZERS|quantizerWire' opensearch-plugin/src/main
rg -n 'ivf_quantized|IvfGroupWriter' crates/lucene-codecs crates/lucene-index
rg -n 'auto_nprobe|set_disk_auto' crates/lucene-ivf
```

## Match evidence to the claim

| Claim | Evidence to add |
|---|---|
| A mapping parameter is accepted | Resolver test, invalid combination and plugin integration request |
| A Java format decodes correctly | Java-produced differential fixture plus corruption and boundary cases |
| Search ordering is preserved | IDs and scores on matched input, ties, filters, deletes and merged segments |
| An optimisation helps | Same input and conditions, before and after measurements and a negative case |
| A new default is discoverable | Settings reference, guide and tested example |

For a port, consult the [parity ledger](https://github.com/huyz0/lucene-rust/blob/main/docs/parity.md) and [porting workflow](../contributing/gates/porting-workflow.md). For a plugin-only feature, document when it is selected and which readers can open its output. Record the version boundary before suggesting migration.
