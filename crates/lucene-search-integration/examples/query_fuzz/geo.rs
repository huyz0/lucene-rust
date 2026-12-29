//! `FuzzGeo`'s queries and sorts.

use std::sync::Arc;

use lucene_search::document::geo::geo3d::{geo3d_doc_values_field, geo3d_point};
use lucene_search::document::geo::{
    lat_lon_doc_values_field, lat_lon_point, lat_lon_shape, xy_doc_values_field, xy_point_field,
    xy_shape, LatLonShapeDocValuesQuery, QueryRelation, XYShapeDocValuesQuery,
};
use lucene_search::document::DocumentQuery;
use lucene_search::extended_query::{DocumentClause, ExtendedQuery};
use lucene_search::multi_segment::OpenSegment;
use lucene_search::top_field::{register_comparator_source, FieldComparatorSource, SortField};
use lucene_search::{Clause, Result};
use lucene_spatial3d::PlanetModel;
use lucene_util::geo::{LatLonGeometry, Polygon};

use super::shapes::{parse_latlon, parse_xy};

fn d(s: &str) -> f64 {
    s.parse().unwrap()
}

fn f(s: &str) -> f32 {
    s.parse().unwrap()
}

fn list(s: &str) -> Vec<f64> {
    s.split(';').map(d).collect()
}

fn relation(s: &str) -> QueryRelation {
    match s {
        "INTERSECTS" => QueryRelation::Intersects,
        "WITHIN" => QueryRelation::Within,
        "DISJOINT" => QueryRelation::Disjoint,
        "CONTAINS" => QueryRelation::Contains,
        other => panic!("relation {other}"),
    }
}

fn polygons(spec: &str) -> Vec<Polygon> {
    parse_latlon(spec)
        .unwrap()
        .into_iter()
        .map(|g| match g {
            LatLonGeometry::Polygon(p) => p,
            other => panic!("{other:?}"),
        })
        .collect()
}

fn bx<Q: DocumentQuery + 'static>(q: Result<Q>) -> Result<Box<dyn DocumentQuery>> {
    q.map(|q| Box::new(q) as Box<dyn DocumentQuery>)
}

fn build(a: &[&str]) -> Result<Box<dyn DocumentQuery>> {
    use lat_lon_doc_values_field as dv;
    use lat_lon_point as ll;
    use xy_doc_values_field as xydv;
    use xy_point_field as xy;
    let wgs84 = &PlanetModel::wgs84();
    match a[0] {
        "box" => ll::new_box_query("ll", d(a[1]), d(a[2]), d(a[3]), d(a[4])),
        "dvbox" => dv::new_slow_box_query("ll", d(a[1]), d(a[2]), d(a[3]), d(a[4])),
        "dist" => ll::new_distance_query("ll", d(a[1]), d(a[2]), d(a[3])),
        "dvdist" => dv::new_slow_distance_query("ll", d(a[1]), d(a[2]), d(a[3])),
        "poly" => ll::new_polygon_query("ll", &polygons(a[1])),
        "dvpoly" => dv::new_slow_polygon_query("ll", &polygons(a[1])),
        "geom" => ll::new_geometry_query("ll", relation(a[1]), &parse_latlon(a[2]).unwrap()),
        "dvgeom" => dv::new_slow_geometry_query("ll", relation(a[1]), &parse_latlon(a[2]).unwrap()),
        "feature" => ll::new_distance_feature_query("ll", f(a[1]), d(a[2]), d(a[3]), d(a[4])),
        "xygeom" => bx(xy::new_geometry_query("xy", &parse_xy(a[1]).unwrap())),
        "xydvgeom" => bx(xydv::new_slow_geometry_query(
            "xy",
            &parse_xy(a[1]).unwrap(),
        )),
        "xybox" => bx(xy::new_box_query("xy", f(a[1]), f(a[2]), f(a[3]), f(a[4]))),
        "xydvbox" => bx(xydv::new_slow_box_query(
            "xy",
            f(a[1]),
            f(a[2]),
            f(a[3]),
            f(a[4]),
        )),
        "xydist" => bx(xy::new_distance_query("xy", f(a[1]), f(a[2]), f(a[3]))),
        "xydvdist" => bx(xydv::new_slow_distance_query(
            "xy",
            f(a[1]),
            f(a[2]),
            f(a[3]),
        )),
        "sgeom" => {
            lat_lon_shape::new_geometry_query("shape", relation(a[1]), &parse_latlon(a[2]).unwrap())
        }
        "sdvgeom" => bx(LatLonShapeDocValuesQuery::new(
            "shape",
            relation(a[1]),
            &parse_latlon(a[2]).unwrap(),
        )),
        "sbox" => {
            let rel = relation(a[1]);
            lat_lon_shape::new_box_query("shape", rel, d(a[2]), d(a[3]), d(a[4]), d(a[5]))
        }
        "sdvbox" => lat_lon_shape::new_slow_doc_values_box_query(
            "shape",
            relation(a[1]),
            d(a[2]),
            d(a[3]),
            d(a[4]),
            d(a[5]),
        ),
        "sxygeom" => xy_shape::new_geometry_query("xs", relation(a[1]), &parse_xy(a[2]).unwrap()),
        "sxydvgeom" => bx(XYShapeDocValuesQuery::new(
            "xs",
            relation(a[1]),
            &parse_xy(a[2]).unwrap(),
        )),
        "sxybox" => {
            let rel = relation(a[1]);
            xy_shape::new_box_query("xs", rel, f(a[2]), f(a[3]), f(a[4]), f(a[5]))
        }
        "sxydvbox" => {
            let rel = relation(a[1]);
            xy_shape::new_slow_doc_values_box_query("xs", rel, f(a[2]), f(a[3]), f(a[4]), f(a[5]))
        }
        "g3dist" => geo3d_point::new_distance_query("g3", wgs84, d(a[1]), d(a[2]), d(a[3])),
        "g3box" => geo3d_point::new_box_query("g3", wgs84, d(a[1]), d(a[2]), d(a[3]), d(a[4])),
        "g3poly" => geo3d_point::new_polygon_query("g3", wgs84, &polygons(a[1])),
        "g3lpoly" => geo3d_point::new_large_polygon_query("g3", wgs84, &polygons(a[1])),
        "g3path" => geo3d_point::new_path_query("g3", &list(a[1]), &list(a[2]), d(a[3]), wgs84),
        other => panic!("geo query {other}"),
    }
}

/// `GQ`'s query, a clause of any other.
pub fn clause(spec: &str) -> Clause {
    let spaced = spec.replace('_', " ");
    let query = build(&spaced.split('~').collect::<Vec<_>>()).unwrap();
    Clause::Extended(Box::new(ExtendedQuery::Document(DocumentClause::new(
        spec,
        query.into(),
    ))))
}

/// The key after `geo:`.
pub fn sort(spec: &str) -> SortField {
    use geo3d_doc_values_field as g3;
    let a: Vec<&str> = spec.split('~').collect();
    let wgs84 = &PlanetModel::wgs84();
    let field = match a[0] {
        "dist" => "ll",
        "xydist" => "xy",
        _ => "g3",
    };
    let source: Arc<dyn FieldComparatorSource> = match a[0] {
        "dist" => lat_lon_doc_values_field::new_distance_sort("ll", d(a[1]), d(a[2]))
            .unwrap()
            .comparator_source(),
        "xydist" => {
            xy_doc_values_field::new_distance_sort("xy", f(a[1]), f(a[2])).comparator_source()
        }
        "g3dist" => g3::new_distance_sort("g3", d(a[1]), d(a[2]), d(a[3]), wgs84)
            .unwrap()
            .comparator_source(),
        "g3path" => g3::new_path_sort("g3", &list(a[1]), &list(a[2]), d(a[3]), wgs84)
            .unwrap()
            .comparator_source(),
        "g3odist" => g3::new_outside_distance_sort("g3", d(a[1]), d(a[2]), d(a[3]), wgs84)
            .unwrap()
            .comparator_source(),
        "g3obox" => g3::new_outside_box_sort("g3", d(a[1]), d(a[2]), d(a[3]), d(a[4]), wgs84)
            .unwrap()
            .comparator_source(),
        other => panic!("geo sort {other}"),
    };
    SortField::custom(field, register_comparator_source(source), false)
}

/// `LatLonPoint.nearest`.
pub fn nearest(segments: &[OpenSegment<'_>], m: &[&str]) -> Result<String> {
    let r = lat_lon_point::nearest(segments, "ll", d(m[1]), d(m[2]), m[3].parse().unwrap())?;
    let hits: Vec<String> = r
        .hits
        .iter()
        .map(|(doc, v)| format!("{doc}:{:x}", v.to_bits()))
        .collect();
    Ok(format!("N {} {}", r.total_hits, hits.join(",")))
}
