//! Shared point hooks for the raw Java generation fixtures and the indexed BKD tests.

use lucene_index::document::{Document, LatLonPoint};
use lucene_search::document::geo::{lat_lon_point, QueryRelation};
use lucene_search::document::DocumentQuery;
use lucene_search::extended_query::DocumentClause;
use lucene_search::query::Clause;
use lucene_test_framework::geo::base_geo_point::GeoPointCase;
use lucene_test_framework::geo::geo_test_util::Rect;
use lucene_util::geo::{GeoEncodingUtils, LatLonGeometry, Polygon};
use std::sync::Arc;

fn clause(key: String, q: Box<dyn DocumentQuery>) -> Clause {
    DocumentClause::new(key, Arc::from(q)).into()
}

pub(super) fn quantize_lat(lat: f64) -> f64 {
    GeoEncodingUtils::decode_latitude(GeoEncodingUtils::encode_latitude(lat).expect("a latitude"))
}

pub(super) fn quantize_lon(lon: f64) -> f64 {
    GeoEncodingUtils::decode_longitude(
        GeoEncodingUtils::encode_longitude(lon).expect("a longitude"),
    )
}

pub(super) fn rect(
    field: &str,
    r: &Rect,
    q: lucene_search::Result<Box<dyn DocumentQuery>>,
) -> Result<Clause, String> {
    Ok(clause(
        format!("box {field} {r:?}"),
        q.map_err(|e| e.to_string())?,
    ))
}

pub(super) fn keyed(
    key: String,
    q: lucene_search::Result<Box<dyn DocumentQuery>>,
) -> Result<Clause, String> {
    Ok(clause(key, q.map_err(|e| e.to_string())?))
}

/// `TestLatLonPointQueries`.
#[derive(Debug, PartialEq)]
pub(super) enum PointCase {
    Indexed,
    /// GenBaseGeoPoint.Capture leaves coordinates untouched and never indexes or searches.
    Capture,
}

impl GeoPointCase for PointCase {
    fn add_point_to_doc(
        &self,
        field: &str,
        doc: &mut Document,
        lat: f64,
        lon: f64,
    ) -> Result<(), String> {
        assert_eq!(*self, Self::Indexed, "capture must not index");
        doc.add(LatLonPoint::new(field, lat, lon).map_err(|e| e.to_string())?);
        Ok(())
    }

    fn new_rect_query(&self, field: &str, r: &Rect) -> Result<Clause, String> {
        assert_eq!(*self, Self::Indexed, "capture must not query");
        let q = lat_lon_point::new_box_query(field, r.min_lat, r.max_lat, r.min_lon, r.max_lon);
        rect(field, r, q)
    }

    fn new_distance_query(
        &self,
        field: &str,
        lat: f64,
        lon: f64,
        radius: f64,
    ) -> Result<Clause, String> {
        assert_eq!(*self, Self::Indexed, "capture must not query");
        let q = lat_lon_point::new_distance_query(field, lat, lon, radius);
        keyed(format!("circle {field} {lat} {lon} {radius}"), q)
    }

    fn new_polygon_query(&self, field: &str, polygons: &[Polygon]) -> Result<Clause, String> {
        assert_eq!(*self, Self::Indexed, "capture must not query");
        let q = lat_lon_point::new_polygon_query(field, polygons);
        keyed(format!("polygon {field} {polygons:?}"), q)
    }

    fn new_geometry_query(
        &self,
        field: &str,
        geometries: &[LatLonGeometry],
    ) -> Result<Clause, String> {
        assert_eq!(*self, Self::Indexed, "capture must not query");
        let q = lat_lon_point::new_geometry_query(field, QueryRelation::Intersects, geometries);
        keyed(format!("geometry {field} {geometries:?}"), q)
    }

    fn quantize_lat(&self, lat: f64) -> f64 {
        if *self == Self::Capture {
            lat
        } else {
            quantize_lat(lat)
        }
    }

    fn quantize_lon(&self, lon: f64) -> f64 {
        if *self == Self::Capture {
            lon
        } else {
            quantize_lon(lon)
        }
    }
}
