//! `geo_centroid` and `geo_bounds` over a `geo_point` field's doc values
//! (`GeoCentroidAggregator`, `GeoBoundsAggregator`): each owning bucket keeps
//! the compensated sums of its points' latitudes and longitudes, their count,
//! and the six extremes `GeoBounds` is built from.

use lucene_util::geo::GeoEncodingUtils;

use crate::metric_aggs::compensated_add;

/// One owning bucket's geo state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoState {
    /// Points seen (`GeoCentroidAggregator.counts`).
    pub count: u64,
    /// `CompensatedSum` of the latitudes: its `value()` and `delta()`.
    pub lat_sum: f64,
    pub lat_delta: f64,
    /// `CompensatedSum` of the longitudes.
    pub lon_sum: f64,
    pub lon_delta: f64,
    /// `AbstractGeoBoundsAggregator`'s `tops` (largest latitude).
    pub top: f64,
    /// `bottoms` (smallest latitude).
    pub bottom: f64,
    /// `posLefts` and `posRights`: the smallest and largest longitude at or
    /// above zero.
    pub pos_left: f64,
    pub pos_right: f64,
    /// `negLefts` and `negRights`: the smallest and largest below zero.
    pub neg_left: f64,
    pub neg_right: f64,
}

impl Default for GeoState {
    fn default() -> Self {
        Self {
            count: 0,
            lat_sum: 0.0,
            lat_delta: 0.0,
            lon_sum: 0.0,
            lon_delta: 0.0,
            top: f64::NEG_INFINITY,
            bottom: f64::INFINITY,
            pos_left: f64::INFINITY,
            pos_right: f64::NEG_INFINITY,
            neg_left: f64::INFINITY,
            neg_right: f64::NEG_INFINITY,
        }
    }
}

/// The latitude and longitude a `LatLonDocValuesField` long stores.
pub fn decode_point(packed: i64) -> (f64, f64) {
    (
        GeoEncodingUtils::decode_latitude((packed >> 32) as i32),
        GeoEncodingUtils::decode_longitude(packed as i32),
    )
}

impl GeoState {
    /// Collects one document's points (its packed values).
    pub fn collect(&mut self, packed: &[i64]) {
        if packed.is_empty() {
            return;
        }
        self.count = self.count.saturating_add(packed.len() as u64);
        for &p in packed {
            let (lat, lon) = decode_point(p);
            compensated_add(&mut self.lat_sum, &mut self.lat_delta, lat);
            compensated_add(&mut self.lon_sum, &mut self.lon_delta, lon);
            if lat > self.top {
                self.top = lat;
            }
            if lat < self.bottom {
                self.bottom = lat;
            }
            if lon >= 0.0 && lon < self.pos_left {
                self.pos_left = lon;
            }
            if lon >= 0.0 && lon > self.pos_right {
                self.pos_right = lon;
            }
            if lon < 0.0 && lon < self.neg_left {
                self.neg_left = lon;
            }
            if lon < 0.0 && lon > self.neg_right {
                self.neg_right = lon;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(lat: f64, lon: f64) -> i64 {
        (i64::from(GeoEncodingUtils::encode_latitude(lat).unwrap()) << 32)
            | (i64::from(GeoEncodingUtils::encode_longitude(lon).unwrap()) & 0xFFFF_FFFF)
    }

    #[test]
    fn an_empty_state_reads_the_infinities_java_starts_from() {
        let s = GeoState::default();
        assert_eq!(
            (s.count, s.top, s.bottom),
            (0, f64::NEG_INFINITY, f64::INFINITY)
        );
        assert_eq!(
            (s.pos_left, s.neg_right),
            (f64::INFINITY, f64::NEG_INFINITY)
        );
    }

    #[test]
    fn the_extremes_split_by_the_sign_of_the_longitude() {
        let mut s = GeoState::default();
        s.collect(&[pack(10.0, 20.0), pack(-5.0, -30.0)]);
        s.collect(&[]);
        s.collect(&[pack(40.0, 0.0), pack(1.0, -10.0)]);
        assert_eq!(s.count, 4);
        assert!((s.top - 40.0).abs() < 1e-6 && (s.bottom + 5.0).abs() < 1e-6);
        assert!(s.pos_left.abs() < 1e-6 && (s.pos_right - 20.0).abs() < 1e-6);
        assert!((s.neg_left + 30.0).abs() < 1e-6 && (s.neg_right + 10.0).abs() < 1e-6);
    }

    #[test]
    fn the_sums_are_the_points_decoded_sums() {
        let mut s = GeoState::default();
        s.collect(&[pack(10.0, 20.0), pack(30.0, 40.0)]);
        assert!((s.lat_sum - 40.0).abs() < 1e-6 && (s.lon_sum - 60.0).abs() < 1e-6);
    }
}
