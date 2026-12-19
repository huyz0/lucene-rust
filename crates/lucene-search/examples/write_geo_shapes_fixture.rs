//! Writes `GenGeoShapes`' corpus through this port's `IndexWriter` -- the
//! same documents (`fixtures/data/geo_shapes/docs.tsv`: `LatLonShape` and
//! `XYShape` triangles and shape doc values), commits and deletes -- for
//! `VerifyGeoShapes` to open with the pinned Lucene version: `CheckIndex`, then
//! every query of `queries.tsv` replayed through Lucene's own
//! `LatLonShape`/`XYShape` queries and the shape doc-values queries, which
//! must answer exactly as they answered over Lucene's own index.
//!
//! The triangles are seven-dimension points with four indexed dimensions,
//! so this is also the BKD writer's real-Lucene check for data dimensions
//! beyond the indexed ones.
//!
//! Usage: `write_geo_shapes_fixture <output-dir>`. The directory must be new or empty.
#![allow(clippy::arithmetic_side_effects)]

#[path = "../tests/support/geo_shapes.rs"]
mod geo_shapes;

fn main() -> std::io::Result<()> {
    let out = std::env::args()
        .nth(1)
        .expect("usage: write_geo_shapes_fixture <output-dir>");
    let out = std::path::Path::new(&out);
    geo_shapes::prepare_output(out)?;
    geo_shapes::write_rust_index(out);
    Ok(())
}
