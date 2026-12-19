//! The shape fields, their doc values and the shape queries, differentially
//! against Lucene 10.5.0: `fixtures/src/GenGeoShapes.java` indexed a seeded
//! corpus of `LatLonShape`/`XYShape` shapes (points, lines, polygons with
//! holes, several shapes per document, the poles and the dateline, slivers,
//! collinear runs, duplicates, documents without the field, four segments
//! with deletions) with their shape doc values, and recorded its answer to
//! ~1600 queries -- every geometry under every relation, indexed and over the
//! doc values. This builds the same queries with
//! `lucene_search::document::geo` and requires the same hits and scores, over
//! Java's index and over an index this port writes from the same documents,
//! whose triangles and doc values must also be Lucene's byte for byte. It
//! also checks `ShapeField`'s triangle encoding and the `ShapeDocValues`
//! tree (bytes, header, centroid, bounding box, `relate`) on their own.

#![allow(clippy::arithmetic_side_effects)]

use std::borrow::Cow;

#[path = "support/geo_shapes.rs"]
mod geo_shapes;
use geo_shapes::{
    latlon_doc_value, latlon_fields, parse_latlon, parse_xy, read, root, write_rust_index,
    xy_doc_value, xy_fields,
};
use lucene_index::document::{
    LatLonShape, LatLonShapeDocValues, ShapeField, ShapeTriangle, XYShape, XYShapeDocValues,
};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::document::geo::{
    lat_lon_shape, xy_shape, LatLonShapeDocValuesQuery, QueryRelation, XYShapeDocValuesQuery,
};
use lucene_search::document::{self as dq, DocumentQuery};
use lucene_search::multi_segment::OpenSegment;
use lucene_store::FsDirectory;
use lucene_util::geo::{LatLonGeometry, XYGeometry};
use lucene_util::test_support::TempDir;
fn relation(s: &str) -> QueryRelation {
    match s {
        "INTERSECTS" => QueryRelation::Intersects,
        "WITHIN" => QueryRelation::Within,
        "DISJOINT" => QueryRelation::Disjoint,
        "CONTAINS" => QueryRelation::Contains,
        other => panic!("{other}"),
    }
}

fn d(s: &str) -> f64 {
    s.parse().unwrap()
}

fn f(s: &str) -> f32 {
    s.parse().unwrap()
}

// ---------------------------------------------------------------- answers

fn hex_bits(hits: &[i32]) -> String {
    let max = hits.iter().copied().max().unwrap_or(-1);
    let mut b = vec![0u8; ((max + 8) / 8) as usize];
    for &d in hits {
        b[(d >> 3) as usize] |= 1 << (d & 7);
    }
    // The highest hit sets a bit in the last byte. Empty input already has zero bytes.
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `VerifyGeoShapes.constant`: `C total hexbits scorebits` or `E message`.
fn constant(
    segments: &[OpenSegment<'_>],
    q: Result<Box<dyn DocumentQuery>, lucene_search::Error>,
) -> String {
    let error = |e: lucene_search::Error| {
        let msg = e.to_string();
        format!("E\t{}", msg.split_once(": ").map_or(&*msg, |m| m.1))
    };
    let q = match q {
        Ok(q) => q,
        Err(e) => return error(e),
    };
    let hits = match dq::search_all(segments, q.as_ref()) {
        Ok(h) => h,
        Err(e) => return error(e),
    };
    let score = hits.first().map_or(0.0, |h| h.score);
    assert!(hits.iter().all(|h| h.score == score), "not constant");
    let ids: Vec<i32> = hits.iter().map(|h| h.doc_id).collect();
    format!(
        "C\t{}\t{}\t{:x}",
        ids.len(),
        hex_bits(&ids),
        score.to_bits()
    )
}

fn bx<Q: DocumentQuery + 'static>(
    q: Result<Q, lucene_search::Error>,
) -> Result<Box<dyn DocumentQuery>, lucene_search::Error> {
    q.map(|q| Box::new(q) as Box<dyn DocumentQuery>)
}

/// `VerifyGeoShapes.run`.
fn run(segments: &[OpenSegment<'_>], a: &[&str]) -> String {
    let field = a[1];
    let rel = relation(a[2]);
    let q = match a[0] {
        "geom" => lat_lon_shape::new_geometry_query(field, rel, &parse_latlon(a[3]).unwrap()),
        "dvgeom" => bx(LatLonShapeDocValuesQuery::new(
            field,
            rel,
            &parse_latlon(a[3]).unwrap(),
        )),
        "box" => lat_lon_shape::new_box_query(field, rel, d(a[3]), d(a[4]), d(a[5]), d(a[6])),
        "dvbox" => lat_lon_shape::new_slow_doc_values_box_query(
            field,
            rel,
            d(a[3]),
            d(a[4]),
            d(a[5]),
            d(a[6]),
        ),
        "xygeom" => xy_shape::new_geometry_query(field, rel, &parse_xy(a[3]).unwrap()),
        "xydvgeom" => bx(XYShapeDocValuesQuery::new(
            field,
            rel,
            &parse_xy(a[3]).unwrap(),
        )),
        "xybox" => xy_shape::new_box_query(field, rel, f(a[3]), f(a[4]), f(a[5]), f(a[6])),
        "xydvbox" => {
            xy_shape::new_slow_doc_values_box_query(field, rel, f(a[3]), f(a[4]), f(a[5]), f(a[6]))
        }
        other => panic!("unknown query {other}"),
    };
    constant(segments, q)
}

/// Every query against `dir`.
fn check_queries(dir: &std::path::Path) {
    let reader = DirectoryReader::open(&FsDirectory::open(dir)).expect("open");
    let opened = reader.open_segments().expect("open segments");
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 4, "segments");
    let queries = read("queries.tsv");
    assert_eq!(queries.lines().count(), 1576, "GenGeoShapes queries");
    for (i, line) in queries.lines().enumerate() {
        let (query, want) = line.split_once("\t=>\t").unwrap();
        let a: Vec<&str> = query.split('\t').collect();
        assert_eq!(
            run(&segments, &a),
            want,
            "queries.tsv line {}: {query}",
            i + 1
        );
    }
}

#[test]
fn every_shape_query_matches_lucene_on_lucenes_index() {
    check_queries(&root().join("index"));
}

#[test]
fn every_shape_query_matches_lucene_on_this_ports_index() {
    let tmp = TempDir::new("geo-shapes-write");
    write_rust_index(tmp.path());
    check_queries(tmp.path());
}

#[test]
fn every_triangle_and_doc_value_is_written_as_lucene_writes_it() {
    // The packed triangles and the binary doc values of the two indexes,
    // segment by segment and document by document.
    let tmp = TempDir::new("geo-shapes-bytes");
    write_rust_index(tmp.path());
    let dump = |dir: &std::path::Path| -> Vec<String> {
        let reader = DirectoryReader::open(&FsDirectory::open(dir)).unwrap();
        let mut out = Vec::new();
        for r in reader.segment_readers() {
            let points = r.points_reader().unwrap();
            let mut infos = r.field_infos().fields.clone();
            infos.sort_by(|a, b| a.name.cmp(&b.name));
            for info in infos {
                out.push(format!(
                    "{} points={}/{}/{} dv={:?}",
                    info.name,
                    info.point_dimension_count,
                    info.point_index_dimension_count,
                    info.point_num_bytes,
                    info.doc_values_type
                ));
                if let Some(pf) = points.field(info.number) {
                    let mut all: Vec<(i32, Vec<u8>)> = points
                        .decode_all_points(info.number)
                        .unwrap()
                        .into_iter()
                        .map(|p| (p.doc_id, p.packed_value))
                        .collect();
                    all.sort();
                    out.push(format!(
                        "  {} points, {} docs, {:?}..{:?}",
                        pf.point_count, pf.doc_count, pf.min_packed_value, pf.max_packed_value,
                    ));
                    out.extend(all.iter().map(|(d, v)| format!("  {d} {v:02x?}")));
                }
                if let Some((meta, data)) = r.doc_values_for_field(info.number) {
                    if let Some(e) = meta.binary_entry(info.number) {
                        let mut values = lucene_codecs::doc_values::BinaryReader::new(data, e);
                        for doc in 0..r.max_doc {
                            if let Some(v) = values.value(doc).unwrap() {
                                out.push(format!("  dv {doc} {v:02x?}"));
                            }
                        }
                    }
                }
            }
        }
        out
    };
    let (rust, java) = (dump(tmp.path()), dump(&root().join("index")));
    assert_eq!(rust.len(), java.len());
    for (r, j) in rust.iter().zip(&java) {
        assert_eq!(r, j);
    }
}

#[test]
fn triangles_encode_and_decode_as_lucene_does() {
    let mut n = 0;
    for line in read("triangles.tsv").lines() {
        let p: Vec<&str> = line.split('\t').collect();
        let v: Vec<&str> = p[0].split(',').collect();
        let i = |k: usize| v[k].parse::<i32>().unwrap();
        let b = |k: usize| v[k] == "true";
        let encoded =
            ShapeField::encode_triangle(i(1), i(0), b(2), i(4), i(3), b(5), i(7), i(6), b(8));
        if p[1] == "E" {
            let e = encoded.unwrap_err().to_string();
            assert!(e.ends_with(p[2]), "{line}: {e}");
            continue;
        }
        let bytes = encoded.unwrap();
        let hex: String = bytes.iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(hex, p[1], "{line}");
        let t = ShapeField::decode_triangle(&bytes);
        let got = format!(
            "{},{},{},{},{},{},{},{},{},{}",
            t.a_x, t.a_y, t.b_x, t.b_y, t.c_x, t.c_y, t.ab, t.bc, t.ca, t.kind
        );
        assert_eq!(got, p[2], "{line}");
        n += 1;
    }
    assert!(n > 1000, "{n}");
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn shape_doc_values_build_and_relate_as_lucene_does() {
    let mut shapes = 0;
    let mut relations = 0;
    let mut current: Option<(bool, Vec<u8>)> = None;
    for line in read("doc_values.tsv").lines() {
        let p: Vec<&str> = line.split('\t').collect();
        if p[0] == "dv" {
            let xy = p[1] == "xy";
            let (bytes, header, centroid, bbox) = if xy {
                let gs = parse_xy(p[3]).unwrap();
                let field = if p[2] == "geometry" {
                    xy_doc_value("f", &gs[0])
                } else {
                    let fs: Vec<ShapeTriangle> =
                        gs.iter().flat_map(|g| xy_fields("f", g)).collect();
                    XYShape::create_doc_value_field_from_fields("f", &fs).unwrap()
                };
                let v = field.doc_values().values();
                let c = field.centroid();
                let b = field.bounding_box();
                (
                    v.binary_value().to_vec(),
                    header_of(v),
                    format!("{},{}", jf(c.x()), jf(c.y())),
                    format!(
                        "{},{},{},{}",
                        jf(b.min_x),
                        jf(b.max_x),
                        jf(b.min_y),
                        jf(b.max_y)
                    ),
                )
            } else {
                let gs = parse_latlon(p[3]).unwrap();
                let field = if p[2] == "geometry" {
                    latlon_doc_value("f", &gs[0])
                } else {
                    let fs: Vec<ShapeTriangle> =
                        gs.iter().flat_map(|g| latlon_fields("f", g)).collect();
                    LatLonShape::create_doc_value_field_from_fields("f", &fs).unwrap()
                };
                let v = field.doc_values().values();
                let c = field.centroid();
                let b = field.bounding_box();
                (
                    v.binary_value().to_vec(),
                    header_of(v),
                    format!("{},{}", jd(c.lat()), jd(c.lon())),
                    format!(
                        "{},{},{},{}",
                        jd(b.min_lat),
                        jd(b.max_lat),
                        jd(b.min_lon),
                        jd(b.max_lon)
                    ),
                )
            };
            assert_eq!(hex(&bytes), p[4], "bytes of {}", p[3]);
            assert_eq!(header, p[5..9].join("\t"), "header of {}", p[3]);
            assert_eq!(centroid, p[9], "centroid of {}", p[3]);
            assert_eq!(bbox, p[10], "bounding box of {}", p[3]);
            // And read back from the bytes alone.
            if xy {
                let dv = XYShapeDocValues::new(Cow::Borrowed(&bytes)).unwrap();
                assert_eq!(header_of(dv.values()), p[5..9].join("\t"));
            } else {
                let dv = LatLonShapeDocValues::new(Cow::Borrowed(&bytes)).unwrap();
                assert_eq!(header_of(dv.values()), p[5..9].join("\t"));
            }
            current = Some((xy, bytes));
            shapes += 1;
        } else {
            let (xy, bytes) = current.as_ref().unwrap();
            let got = if *xy {
                let c = XYGeometry::create(&parse_xy(p[1]).unwrap()).unwrap();
                XYShape::create_xy_shape_doc_values(bytes)
                    .unwrap()
                    .values()
                    .relate(c.as_ref())
                    .unwrap()
            } else {
                let c = LatLonGeometry::create(&parse_latlon(p[1]).unwrap()).unwrap();
                LatLonShape::create_lat_lon_shape_doc_values(bytes)
                    .unwrap()
                    .values()
                    .relate(c.as_ref())
                    .unwrap()
            };
            assert_eq!(java_relation(got), p[2], "{line}");
            relations += 1;
        }
    }
    assert!(shapes >= 140 && relations >= 700, "{shapes} {relations}");
}

/// `ShapeAccess.header`.
fn header_of(v: &lucene_index::document::ShapeDocValues<'_>) -> String {
    format!(
        "{}\t{},{},{},{}\t{},{}\t{}",
        v.number_of_terms(),
        v.encoded_min_x(),
        v.encoded_max_x(),
        v.encoded_min_y(),
        v.encoded_max_y(),
        v.encoded_centroid_x(),
        v.encoded_centroid_y(),
        v.highest_dimension()
    )
}

fn jd(v: f64) -> String {
    lucene_util::geo::java_double_string(v)
}

fn jf(v: f32) -> String {
    lucene_util::geo::java_float_string(v)
}

fn java_relation(r: lucene_util::geo::Relation) -> &'static str {
    match r {
        lucene_util::geo::Relation::CellInsideQuery => "CELL_INSIDE_QUERY",
        lucene_util::geo::Relation::CellOutsideQuery => "CELL_OUTSIDE_QUERY",
        lucene_util::geo::Relation::CellCrossesQuery => "CELL_CROSSES_QUERY",
    }
}

#[test]
fn fixture_output_preserves_existing_files() {
    let tmp = TempDir::new("geo-output");
    let dir = tmp.join("index");
    geo_shapes::prepare_output(&dir).unwrap();
    geo_shapes::prepare_output(&dir).unwrap();
    let marker = dir.join("previous.txt");
    std::fs::write(&marker, "keep").unwrap();
    assert_eq!(
        geo_shapes::prepare_output(&dir).unwrap_err().kind(),
        std::io::ErrorKind::DirectoryNotEmpty
    );
    assert_eq!(std::fs::read_to_string(marker).unwrap(), "keep");
}
