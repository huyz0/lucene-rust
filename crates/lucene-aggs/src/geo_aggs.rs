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

/// Sorted packed points need not map to sorted cells. Group duplicates
/// before the collector counts a document once per distinct cell.
pub(crate) fn map_cells(points: &mut Vec<i64>, grid: &dyn crate::bucket_aggs::CellKey) {
    points.retain_mut(|v| match grid.key(*v) {
        Some(key) => {
            *v = key;
            true
        }
        None => false,
    });
    points.sort_unstable();
}

/// OpenSearch's unbounded point grids. The planner only requests grids with
/// at most 32,768 possible keys, so the complete set fits in the shard reply.
#[derive(Debug, Clone, Copy)]
pub enum Grid {
    Hash(u8),
    Tile(u8),
}

impl crate::bucket_aggs::CellKey for Grid {
    fn key(&self, packed: i64) -> Option<i64> {
        match *self {
            // Geohash.longEncode: the doc values already hold the encoded
            // coordinates. Flip the signs, then interleave longitude first.
            Self::Hash(p @ 1..=3) => {
                let lat = (packed >> 32) as i32 ^ i32::MIN;
                let lon = packed as i32 ^ i32::MIN;
                let code = lucene_util::bit_util::interleave(lat, lon) as u64;
                let shift = 64 - 5 * u32::from(p);
                Some(((code >> shift) << 4) as i64 | i64::from(p))
            }
            // GeoTileUtils.longEncode, including its clipping at both poles.
            Self::Tile(z @ 0..=7) => {
                use std::f64::consts::{FRAC_PI_2, PI};
                let (lat, lon) = decode_point(packed);
                let tiles = f64::from(1_u32 << z);
                let sin = lucene_util::sloppy_math::cos(FRAC_PI_2 - lat.to_radians());
                let y = 0.5 - ((1.0 + sin) / (1.0 - sin)).ln() / (4.0 * PI);
                let tile = |v: f64| (v * tiles).floor().clamp(0.0, tiles - 1.0) as i64;
                Some((i64::from(z) << 58) | (tile((lon + 180.0) / 360.0) << 29) | tile(y))
            }
            _ => None,
        }
    }
}

/// GeoDistanceRangeAggregatorFactory.DistanceSource, for arc distances.
/// Uses the range collector's per-document numeric values interface.
#[derive(Debug, Clone)]
pub struct ArcDistances {
    pub field: String,
    pub lat: f64,
    pub lon: f64,
    pub meters_per_unit: f64,
}

struct Distances<'a> {
    origin: lucene_util::sloppy_math::HaversinOrigin,
    meters_per_unit: f64,
    single: Option<Box<lucene_codecs::doc_values::NumericReader<'a>>>,
    points: Box<dyn lucene_search::reader::SortedNumericDocValues + 'a>,
}

impl crate::bucket_aggs::ScriptValuesSource for ArcDistances {
    fn open<'a>(
        &self,
        reader: &'a lucene_search::directory_reader::SegmentReader,
    ) -> lucene_search::Result<Box<dyn crate::bucket_aggs::ScriptValues + 'a>> {
        Ok(Box::new(Distances {
            origin: lucene_util::sloppy_math::HaversinOrigin::new(self.lat, self.lon),
            meters_per_unit: self.meters_per_unit,
            single: crate::metric_aggs::single_column(reader, &self.field)?,
            points: lucene_search::reader::doc_values::get_sorted_numeric(reader, &self.field)?,
        }))
    }
}

impl Distances<'_> {
    #[inline(always)]
    fn distance(&self, packed: i64) -> i64 {
        let (lat, lon) = decode_point(packed);
        lucene_util::numeric_utils::double_to_sortable_long(
            self.origin.meters(lat, lon) / self.meters_per_unit,
        )
    }
}

impl crate::bucket_aggs::ScriptValues for Distances<'_> {
    fn values(&mut self, doc: i32, out: &mut Vec<i64>) -> lucene_search::Result<()> {
        if self.points.advance_exact(doc)? {
            let start = out.len();
            for _ in 0..self.points.doc_value_count() {
                let point = self.points.next_value()?;
                out.push(self.distance(point));
            }
            out[start..].sort_unstable();
        }
        Ok(())
    }

    fn fill_docs(
        &mut self,
        base: i32,
        docs: &[i32],
        vals: &mut [i64],
        bits: &mut [u64],
    ) -> lucene_search::Result<bool> {
        // Only a contiguous window of matches on a single-valued column.
        // Leave holes in the presence mask for documents missing the field.
        let Some(column) = &mut self.single else {
            return Ok(false);
        };
        if docs.len() != vals.len()
            || !docs
                .iter()
                .enumerate()
                .all(|(i, &doc)| doc.wrapping_sub(base) as usize == i)
        {
            return Ok(false);
        }
        column.fill_window(base, vals, bits)?;
        for (i, value) in vals.iter_mut().enumerate() {
            if bits[i >> 6] >> (i & 63) & 1 != 0 {
                *value = self.distance(*value);
            }
        }
        Ok(true)
    }

    fn mapped(&mut self, _: i32, _: &[f64], _: &mut Vec<i64>) -> lucene_search::Result<()> {
        Err(lucene_search::Error::TermsAggType(
            "distance source requires packed points".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_distances_sort_each_documents_values_in_the_requested_unit() {
        use crate::bucket_aggs::ScriptValuesSource;
        use lucene_index::document::{Document, SortedNumericDocValuesField};
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;
        use lucene_search::directory_reader::DirectoryReader;
        use lucene_util::numeric_utils::sortable_long_to_double;

        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            let mut doc = Document::new();
            for lat in [-1.0, 0.0] {
                doc.add(SortedNumericDocValuesField::new("loc", pack(lat, 0.0)));
            }
            doc.add(SortedNumericDocValuesField::new("single", pack(-1.0, 0.0)));
            writer.add_fields_document(&doc).unwrap();
            writer.add_fields_document(&Document::new()).unwrap();
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir).unwrap();
        let source = ArcDistances {
            field: "loc".into(),
            lat: 0.0,
            lon: 0.0,
            meters_per_unit: 1000.0,
        };
        let readers = reader.segment_readers();
        let mut distances = source.open(&readers[0]).unwrap();
        let mut out = vec![42];
        distances.values(0, &mut out).unwrap();
        distances.values(1, &mut out).unwrap();
        assert_eq!(out.len(), 3);
        assert_eq!(&out[..2], &[42, 0]);
        assert!((sortable_long_to_double(out[2]) - 111.195).abs() < 0.001);
        assert!(distances.mapped(0, &[], &mut out).is_err());
        let mut vals = [0; 2];
        let mut bits = [0];
        assert!(!distances
            .fill_docs(0, &[0, 1], &mut vals, &mut bits)
            .unwrap());
        let single = ArcDistances {
            field: "single".into(),
            ..source
        };
        let mut distances = single.open(&readers[0]).unwrap();
        assert!(!distances.fill_docs(0, &[1], &mut vals, &mut bits).unwrap());
        assert!(distances
            .fill_docs(0, &[0, 1], &mut vals, &mut bits)
            .unwrap());
        assert_eq!(bits[0] & 3, 1);
        assert_eq!(vals[0], out[2]);
    }

    #[test]
    fn grid_keys_use_signed_coordinates_and_clip_poles() {
        use crate::bucket_aggs::CellKey;
        assert_eq!(Grid::Hash(1).key(pack(0.0, 0.0)), Some((24 << 4) | 1));
        assert_eq!(Grid::Hash(3).key(pack(-90.0, -180.0)), Some(3));
        assert_eq!(Grid::Tile(0).key(pack(0.0, 0.0)), Some(0));
        assert_eq!(Grid::Tile(5).key(pack(-90.0, -180.0)), Some((5 << 58) | 31));
        assert_eq!(
            Grid::Tile(1).key(pack(89.0, 1.0)),
            Some((1 << 58) | (1 << 29))
        );
        assert_eq!(Grid::Tile(8).key(0), None);
    }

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
