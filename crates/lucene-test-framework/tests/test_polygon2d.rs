//! Lucene's `TestPolygon2D`, through the public `LatLonGeometry::create`
//! (which builds the `Polygon2D` component): a polygon with a hole and an
//! island, the pac-man shape, the bounding box, and the soundness of
//! `relate` (a cell reported inside has only contained points, a cell
//! reported outside has none) on random polygons.

use lucene_test_framework::geo::geo_test_util::{
    contains_slowly, next_box_near, next_point_near, next_point_near_box, next_polygon, Rect,
};
use lucene_util::geo::{Component2D, LatLonGeometry, Polygon};
use lucene_util::java_random::JavaRandom;
use lucene_util::point_values_relation::Relation;

fn component(polygons: Vec<Polygon>) -> Box<dyn Component2D> {
    let geometries: Vec<LatLonGeometry> =
        polygons.into_iter().map(LatLonGeometry::Polygon).collect();
    LatLonGeometry::create(&geometries).unwrap()
}

fn random_polygon(r: &mut JavaRandom) -> Polygon {
    loop {
        if let Ok(p) = next_polygon(r) {
            return p;
        }
    }
}

fn in_rect(rect: &Rect, lat: f64, lon: f64) -> bool {
    lat >= rect.min_lat && lat <= rect.max_lat && lon >= rect.min_lon && lon <= rect.max_lon
}

/// Three boxes: an island inside a hole inside a shape.
#[test]
fn test_multi_polygon() {
    let hole = Polygon::new(
        &[-10.0, -10.0, 10.0, 10.0, -10.0],
        &[-10.0, 10.0, 10.0, -10.0, -10.0],
        vec![],
    )
    .unwrap();
    let outer = Polygon::new(
        &[-50.0, -50.0, 50.0, 50.0, -50.0],
        &[-50.0, 50.0, 50.0, -50.0, -50.0],
        vec![hole],
    )
    .unwrap();
    let island = Polygon::new(
        &[-5.0, -5.0, 5.0, 5.0, -5.0],
        &[-5.0, 5.0, 5.0, -5.0, -5.0],
        vec![],
    )
    .unwrap();
    let polygon = component(vec![outer, island]);

    assert!(polygon.contains(-2.0, 2.0)); // on the island
    assert!(!polygon.contains(-6.0, 6.0)); // in the hole
    assert!(polygon.contains(-25.0, 25.0)); // on the mainland
    assert!(!polygon.contains(-51.0, 51.0)); // in the ocean

    assert_eq!(
        polygon.relate(-2.0, 2.0, -2.0, 2.0),
        Relation::CellInsideQuery
    );
    assert_eq!(
        polygon.relate(6.0, 7.0, 6.0, 7.0),
        Relation::CellOutsideQuery
    );
    assert_eq!(
        polygon.relate(24.0, 25.0, 24.0, 25.0),
        Relation::CellInsideQuery
    );
    assert_eq!(
        polygon.relate(51.0, 52.0, 51.0, 52.0),
        Relation::CellOutsideQuery
    );
    assert_eq!(
        polygon.relate(-60.0, 60.0, -60.0, 60.0),
        Relation::CellCrossesQuery
    );
    assert_eq!(
        polygon.relate(49.0, 51.0, 49.0, 51.0),
        Relation::CellCrossesQuery
    );
    assert_eq!(
        polygon.relate(9.0, 11.0, 9.0, 11.0),
        Relation::CellCrossesQuery
    );
    assert_eq!(
        polygon.relate(5.0, 6.0, 5.0, 6.0),
        Relation::CellCrossesQuery
    );
}

#[test]
fn test_pac_man() {
    let px = [
        0.0, 10.0, 10.0, 0.0, -8.0, -10.0, -8.0, 0.0, 10.0, 10.0, 0.0,
    ];
    let py = [0.0, 5.0, 9.0, 10.0, 9.0, 0.0, -9.0, -10.0, -9.0, -5.0, 0.0];
    let polygon = component(vec![Polygon::new(&py, &px, vec![]).unwrap()]);
    // the cell crosses the mouth
    assert_eq!(
        polygon.relate(-1.0, 1.0, 2.0, 11.0),
        Relation::CellCrossesQuery
    );
}

/// `testBoundingBox` and `testBoundingBoxEdgeCases`: a point inside the
/// polygon is inside its bounding box.
#[test]
fn test_bounding_box() {
    let mut r = JavaRandom::new(5);
    for _ in 0..100 {
        let polygon = random_polygon(&mut r);
        let component = component(vec![polygon.clone()]);
        for _ in 0..100 {
            let [lat, lon] = next_point_near(&mut r, &polygon);
            if component.contains(lon, lat) {
                assert!(lat >= polygon.min_lat && lat <= polygon.max_lat);
                assert!(lon >= polygon.min_lon && lon <= polygon.max_lon);
                assert!(lat >= component.min_y() && lat <= component.max_y());
                assert!(lon >= component.min_x() && lon <= component.max_x());
            }
        }
    }
}

/// `testContainsRandom` and `testContainsEdgeCases`: when `relate` says the
/// box is inside the polygon, every point of the box is contained.
#[test]
fn test_contains_random() {
    let mut decided = 0;
    let mut r = JavaRandom::new(6);
    for _ in 0..300 {
        let polygon = random_polygon(&mut r);
        let component = component(vec![polygon.clone()]);
        for _ in 0..10 {
            let rect = next_box_near(&mut r, &polygon);
            if component.relate(rect.min_lon, rect.max_lon, rect.min_lat, rect.max_lat)
                != Relation::CellInsideQuery
            {
                continue;
            }
            decided += 1;
            for _ in 0..100 {
                let [lat, lon] = next_point_near_box(&mut r, &rect);
                if in_rect(&rect, lat, lon) {
                    assert!(component.contains(lon, lat), "({lat}, {lon}) in {rect:?}");
                }
            }
            for _ in 0..20 {
                let [lat, lon] = next_point_near(&mut r, &polygon);
                if in_rect(&rect, lat, lon) {
                    assert!(component.contains(lon, lat), "({lat}, {lon}) in {rect:?}");
                }
            }
        }
    }
    assert!(decided > 0, "relate never answered with CellInsideQuery");
}

/// `testIntersectRandom` and `testIntersectEdgeCases`: when `relate` says the
/// box is outside the polygon, no point of the box is contained.
#[test]
fn test_intersect_random() {
    let mut decided = 0;
    let mut r = JavaRandom::new(7);
    for _ in 0..300 {
        let polygon = random_polygon(&mut r);
        let component = component(vec![polygon.clone()]);
        for _ in 0..10 {
            let rect = next_box_near(&mut r, &polygon);
            if component.relate(rect.min_lon, rect.max_lon, rect.min_lat, rect.max_lat)
                != Relation::CellOutsideQuery
            {
                continue;
            }
            decided += 1;
            for _ in 0..100 {
                let [lat, lon] = next_point_near_box(&mut r, &rect);
                if in_rect(&rect, lat, lon) {
                    assert!(!component.contains(lon, lat), "({lat}, {lon}) in {rect:?}");
                }
            }
            for _ in 0..20 {
                let [lat, lon] = next_point_near(&mut r, &polygon);
                if in_rect(&rect, lat, lon) {
                    assert!(!component.contains(lon, lat), "({lat}, {lon}) in {rect:?}");
                }
            }
        }
    }
    assert!(decided > 0, "relate never answered with CellOutsideQuery");
}

/// `testContainsAgainstOriginal`: against the slow even-odd test, on polygons
/// without holes.
#[test]
fn test_contains_against_original() {
    let mut r = JavaRandom::new(8);
    let mut checked = 0;
    for _ in 0..300 {
        let polygon = random_polygon(&mut r);
        if !polygon.holes().is_empty() {
            continue;
        }
        let component = component(vec![polygon.clone()]);
        for _ in 0..1000 {
            let [lat, lon] = next_point_near(&mut r, &polygon);
            let expected = contains_slowly(&polygon, lat, lon).unwrap();
            assert_eq!(
                component.contains(lon, lat),
                expected,
                "({lat}, {lon}) in {polygon:?}"
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no random polygon without holes was drawn");
}
