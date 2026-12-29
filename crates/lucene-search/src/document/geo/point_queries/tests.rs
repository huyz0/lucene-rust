#![cfg(test)]
use super::*;

/// A visitor whose answers are fixed: `relate` says `rel`, `intersects`
/// says `hit`, `contains` says `within` (or fails).
struct Fixed {
    rel: Relation,
    hit: bool,
    within: Option<WithinRelation>,
}

impl SpatialVisitor for Fixed {
    fn relate(&self, _min: &[u8], _max: &[u8]) -> Relation {
        self.rel
    }
    fn intersects(&self, _packed: &[u8]) -> bool {
        self.hit
    }
    fn contains(&self, _packed: &[u8]) -> std::result::Result<WithinRelation, GeoError> {
        self.within
            .ok_or_else(|| GeoError::IllegalArgument("no withinPoint".into()))
    }
}

#[test]
fn spatial_walks_set_clear_and_exclude_as_java() {
    let v = Fixed {
        rel: Relation::CellCrossesQuery,
        hit: true,
        within: Some(WithinRelation::NotWithin),
    };
    let p = [0u8; 8];
    // CONTAINS: a cell inside excludes; NOTWITHIN excludes; CANDIDATE sets.
    let mut w = SpatialWalk::new(&v, QueryRelation::Contains, Walk::ContainsDense, 8);
    w.visit(1);
    w.visit_with_value(2, &p);
    assert!(get_doc(&w.excluded, 1) && get_doc(&w.excluded, 2));
    assert!(!get_doc(&w.result, 2));
    let cand = Fixed {
        within: Some(WithinRelation::Candidate),
        ..v
    };
    let mut w = SpatialWalk::new(&cand, QueryRelation::Contains, Walk::ContainsDense, 8);
    w.visit_with_value(3, &p);
    assert!(get_doc(&w.result, 3));
    assert_eq!(cand.leaf(QueryRelation::Contains, &p), Ok(true));
    // A failing `contains` is kept, and the walk goes on.
    let bad = Fixed { within: None, ..v };
    let mut w = SpatialWalk::new(&bad, QueryRelation::Contains, Walk::ContainsDense, 8);
    w.visit_with_value(4, &p);
    assert!(w.error.is_some());
    let mut w = SpatialWalk::new(&bad, QueryRelation::Contains, Walk::Forward, 8);
    w.visit_with_value(4, &p);
    assert!(w.error.is_some() && w.hits.is_empty());
    // The estimate walk only relates; any-hits stops at the first hit.
    let mut w = SpatialWalk::new(&v, QueryRelation::Within, Walk::Estimate, 8);
    w.visit(0);
    w.visit_with_value(0, &p);
    assert_eq!(w.compare(&p, &p), Relation::CellCrossesQuery);
    let inside = Fixed {
        rel: Relation::CellInsideQuery,
        ..v
    };
    let mut w = SpatialWalk::new(&inside, QueryRelation::Within, Walk::AnyHits, 0);
    assert_eq!(w.compare(&p, &p), Relation::CellOutsideQuery);
    assert!(w.found);
    assert_eq!(w.compare(&p, &p), Relation::CellOutsideQuery);
    let mut w = SpatialWalk::new(&v, QueryRelation::Within, Walk::AnyHits, 0);
    w.visit(5);
    assert!(w.found);
    // Dense: a failing point excludes its document for good.
    let miss = Fixed { hit: false, ..v };
    let mut w = SpatialWalk::new(&miss, QueryRelation::Within, Walk::Dense, 8);
    w.visit_with_value(6, &p);
    w.visit(7);
    assert!(get_doc(&w.excluded, 6) && get_doc(&w.result, 7));
    // The shallow inverse walk clears inside cells only.
    let mut w = SpatialWalk::new(&v, QueryRelation::Disjoint, Walk::ShallowInverse, 8);
    w.result = FixedBitSet::new(8);
    w.result.set_range(0, 8);
    w.visit_with_value(1, &p);
    w.visit(2);
    assert!(get_doc(&w.result, 1) && !get_doc(&w.result, 2));
    // Out-of-segment doc ids from a corrupt tree set nothing; the first
    // is remembered, and fails the walk.
    let mut w = SpatialWalk::new(&v, QueryRelation::Intersects, Walk::Forward, 8);
    w.visit(9);
    w.visit(-1);
    let e = w.hits.finish("f").err().unwrap();
    assert!(
        e.to_string()
            .contains("points of field f name document 9, outside the segment's 0..8"),
        "{e}"
    );
    let mut w = SpatialWalk::new(&v, QueryRelation::Disjoint, Walk::Inverse, 8);
    w.result = FixedBitSet::new(8);
    w.visit_many(&[3, 99]);
    assert_eq!(w.bad, Some(99));
    let mut w = SpatialWalk::new(&v, QueryRelation::Within, Walk::ContainsDense, 8);
    w.visit_many(&[-5]);
    assert_eq!(w.bad, Some(-5));
    assert!(check_walk(None, "f", 8).is_ok());

    // Runs, ranges and bit-set leaves write what the same ids one by one
    // would.
    let mut w = SpatialWalk::new(&v, QueryRelation::Intersects, Walk::Forward, 200);
    w.visit_run(&[1, 2], &p);
    assert!(w.visit_range(10, 5));
    assert!(w.visit_bitset(&[0b101], 128, 2));
    let got: Vec<i32> = (0..200).filter(|&d| w.hits.seen(d)).collect();
    assert_eq!(got, [1, 2, 10, 11, 12, 13, 14, 128, 130]);
    // A bit-set leaf off a word boundary falls back to the id list.
    assert!(!w.visit_bitset(&[1], 3, 1));
    // The inverse walk clears; a run failing the leaf test (under
    // DISJOINT, one that intersects) is cleared, one passing it kept.
    let mut w = SpatialWalk::new(&v, QueryRelation::Disjoint, Walk::Inverse, 200);
    w.result = FixedBitSet::new(200);
    w.result.set_range(0, 200);
    w.visit_run(&[4], &p);
    assert!(w.visit_range(10, 5));
    assert!(w.visit_bitset(&[u64::MAX], 64, 64));
    assert_eq!(w.result.cardinality(), 200 - 1 - 5 - 64);
    assert!(!w.result.get(4) && !w.result.get(12) && !w.result.get(100));
    let mut w = SpatialWalk::new(&miss, QueryRelation::Disjoint, Walk::Inverse, 200);
    w.result = FixedBitSet::new(200);
    w.result.set_range(0, 200);
    w.visit_run(&[4], &p);
    assert!(w.result.get(4));
    // The dense walk sends a run to `excluded` on a miss.
    let mut w = SpatialWalk::new(&miss, QueryRelation::Within, Walk::Dense, 8);
    w.visit_run(&[5, 6], &p);
    assert!(get_doc(&w.excluded, 5) && get_doc(&w.excluded, 6));
    assert_eq!(w.result.cardinality(), 0);
    // Out-of-segment ranges and bits set nothing past the end and fail
    // the walk.
    let mut w = SpatialWalk::new(&v, QueryRelation::Intersects, Walk::Forward, 100);
    assert!(w.visit_range(98, 5));
    assert!(w.hits.finish("f").is_err());
    let mut w = SpatialWalk::new(&v, QueryRelation::Intersects, Walk::Forward, 100);
    assert!(w.visit_bitset(&[u64::MAX], 64, 64));
    assert_eq!((0..100).filter(|&d| w.hits.seen(d)).count(), 36);
    assert!(w.hits.finish("f").is_err());
    let mut w = SpatialWalk::new(&v, QueryRelation::Within, Walk::AnyHits, 8);
    assert!(w.visit_range(0, 1));
    assert!(w.found);
}

#[test]
fn transpose_swaps_inside_and_outside() {
    assert_eq!(
        transpose(Relation::CellInsideQuery),
        Relation::CellOutsideQuery
    );
    assert_eq!(
        transpose(Relation::CellOutsideQuery),
        Relation::CellInsideQuery
    );
    assert_eq!(
        transpose(Relation::CellCrossesQuery),
        Relation::CellCrossesQuery
    );
}

#[test]
fn distance_query_validates_like_java() {
    let e = LatLonPointDistanceQuery::new("f", 0.0, 0.0, -1.0).unwrap_err();
    assert!(
        e.to_string().contains("radiusMeters: '-1.0' is invalid"),
        "{e}"
    );
    assert!(LatLonPointDistanceQuery::new("f", 0.0, 0.0, f64::NAN).is_err());
    assert!(LatLonPointDistanceQuery::new("f", 91.0, 0.0, 1.0).is_err());
    assert!(LatLonPointDistanceQuery::new("f", 0.0, 181.0, 1.0).is_err());
    let q = LatLonPointDistanceQuery::new("f", 10.0, 179.9, 50_000.0).unwrap();
    assert_eq!(q.weight.min_lon, i32::MIN, "the box crosses the dateline");
    let near = lucene_index::document::LatLonPoint::encode(10.0, -179.95).unwrap();
    let far = lucene_index::document::LatLonPoint::encode(10.0, 170.0).unwrap();
    assert!(q.matches(&near));
    assert!(!q.matches(&far));
    let lo = lucene_index::document::LatLonPoint::encode(-50.0, -50.0).unwrap();
    let hi = lucene_index::document::LatLonPoint::encode(-40.0, -40.0).unwrap();
    assert_eq!(q.relate(&lo, &hi), Relation::CellOutsideQuery);
}

#[test]
fn point_query_rejects_unsupported_relations() {
    use lucene_util::geo::{Line, Point};
    let line = LatLonGeometry::Line(Line::new(&[0.0, 1.0], &[0.0, 1.0]).unwrap());
    let e =
        LatLonPointQuery::new("f", QueryRelation::Within, std::slice::from_ref(&line)).unwrap_err();
    assert!(e.to_string().contains("WITHIN queries with line"), "{e}");
    let e = LatLonPointQuery::new("f", QueryRelation::Contains, &[line]).unwrap_err();
    assert!(
        e.to_string().contains("CONTAINS queries with non-points"),
        "{e}"
    );
    assert!(LatLonPointQuery::new("f", QueryRelation::Intersects, &[]).is_err());
    let at = lucene_index::document::LatLonPoint::encode(1.0, 2.0).unwrap();
    let p = LatLonGeometry::Point(
        Point::new(
            GeoEncodingUtils::decode_latitude_bytes(&at, 0),
            GeoEncodingUtils::decode_longitude_bytes(&at, 4),
        )
        .unwrap(),
    );
    let q = LatLonPointQuery::new("f", QueryRelation::Contains, &[p]).unwrap();
    assert_eq!(q.visitor.contains(&at).unwrap(), WithinRelation::Candidate);
    assert!(format!("{q:?}").contains("LatLonPointVisitor"));
    assert!(XYPointInGeometryQuery::new("f", &[]).is_err());
}

#[test]
fn check_compatible_messages() {
    let e = check_shape("f", 1, 4, "LatLonPoint").unwrap_err();
    assert!(e.to_string().contains("numDims=1"), "{e}");
    let e = check_shape("f", 2, 8, "XYPoint").unwrap_err();
    assert!(
        e.to_string().contains("bytesPerDim=8") && e.to_string().contains("XYPoint"),
        "{e}"
    );
    assert!(check_shape("f", 2, 4, "XYPoint").is_ok());
    assert!(check_shape("f", 0, 0, "XYPoint").is_ok());
}

#[test]
fn distance_bulk_visits_set_and_clear_only_the_requested_documents() {
    let q = LatLonPointDistanceQuery::new("p", 0., 0., 1.).unwrap();
    let mut forward = DistanceVisitor {
        q: &q,
        hits: DocHits::new(102_400),
    };
    assert!(forward.visit_range(62, 4));
    assert!(forward.visit_range(200, 1));
    assert!(!forward.visit_bitset(&[1], 1, 1));
    assert!(forward.visit_bitset(&[0b1100], 64, 2));
    let forward = forward.hits.finish("p").unwrap();
    let found: Vec<i32> = (0..102_400).filter(|&d| forward.seen(d)).collect();
    assert_eq!(found, [62, 63, 64, 65, 66, 67, 200]);
    let mut all = FixedBitSet::new(128);
    all.set_range(62, 68);
    let mut inverse = InverseDistanceVisitor {
        q: &q,
        result: all,
        bad: None,
    };
    assert!(inverse.visit_range(63, 2));
    assert!(inverse.visit_bitset(&[0b1100], 64, 2));
    assert_eq!(inverse.bad, None);
    assert_eq!(
        (0..128)
            .filter(|&i| inverse.result.get(i))
            .collect::<Vec<_>>(),
        [62, 65]
    );
}

/// `BooleanQuery.Builder.add` counts a clause per geometry; a geometry a
/// `CONTAINS` cannot hold still answers before the limit is reached.
#[test]
fn contains_refuses_more_geometries_than_clauses() {
    use crate::document::geo::{lat_lon_point, lat_lon_shape, xy_shape};
    use lucene_util::geo::{Point, XYPoint};
    let points = |n: u16| -> Vec<LatLonGeometry> {
        (0..n)
            .map(|i| LatLonGeometry::Point(Point::new(0.0, f64::from(i) / 1024.0).unwrap()))
            .collect()
    };
    let xy = |n: u16| -> Vec<XYGeometry> {
        (0..n)
            .map(|i| XYGeometry::Point(XYPoint::new(0.0, f32::from(i)).unwrap()))
            .collect()
    };
    let contains = QueryRelation::Contains;
    for (n, fits) in [(1024, true), (1025, false)] {
        for got in [
            lat_lon_point::new_geometry_query("f", contains, &points(n)),
            lat_lon_shape::new_geometry_query("f", contains, &points(n)),
            xy_shape::new_geometry_query("f", contains, &xy(n)),
        ] {
            match got {
                Ok(_) => assert!(fits),
                Err(e) => {
                    assert!(!fits);
                    assert!(e.to_string().contains("maxClauseCount is set to 1024"));
                }
            }
        }
    }
    let mut mixed = points(1025);
    mixed[5] = LatLonGeometry::Rectangle(Rectangle::new(0.0, 1.0, 0.0, 1.0).unwrap());
    assert!(lat_lon_point::new_geometry_query("f", contains, &mixed).is_ok());
}
