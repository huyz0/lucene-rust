# lucene-arrow

Reads a Lucene index as Arrow record batches for pyarrow, Polars and DuckDB, with filters, projections
and SQL pushed into the index scan. The Python module is `lucene_arrow`; it loads the native library
`liblucene_ffi`, which this package bundles.

There is no published release yet. Install from a checkout of
<https://github.com/zeroio/lucene-rust>, with a Rust toolchain on the path:

```sh
pip install ./crates/lucene-ffi/python
```

The guide is at <https://zeroio.github.io/lucene-rust/guides/arrow.html>.
