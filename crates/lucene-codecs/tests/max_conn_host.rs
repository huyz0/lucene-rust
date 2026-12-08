//! `maxConn` follows the Lucene the host runs: 1 is accepted before 10.6.1,
//! which says "greater than 1" and refuses it.

use lucene_codecs::bitvectors::HnswBitVectorsFormat;
use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
use lucene_util::version::Version;

// This binary is its own process: it may set the host.
#[test]
fn a_max_conn_of_one_is_refused_from_lucene_10_6_1() {
    Version::set_host(Version::LUCENE_10_6_0);
    assert!(KnnVectorsFormat::hnsw(1, 100).is_ok());
    assert!(HnswBitVectorsFormat::new(1, 100).is_ok());
    let old = KnnVectorsFormat::hnsw(0, 100).unwrap_err().to_string();
    assert_eq!(
        old,
        "maxConn must be positive and less than or equal to 512; maxConn=0"
    );

    Version::set_host(Version::LUCENE_10_6_1);
    let new = KnnVectorsFormat::hnsw(1, 100).unwrap_err().to_string();
    assert_eq!(
        new,
        "maxConn must be greater than 1 and less than or equal to 512; maxConn=1"
    );
    assert!(HnswBitVectorsFormat::new(1, 100).is_err());
    assert!(KnnVectorsFormat::hnsw(2, 100).is_ok());
    assert!(HnswBitVectorsFormat::new(2, 100).is_ok());
}
