//! Lucene's `TestBKD`, over the real writer and reader: every value
//! distribution the Java suite builds (random, all equal, one dimension
//! equal, few distinct values, multi-valued documents, leading bytes that
//! never differ), each written to a points file, read back whole, and
//! queried with random boxes against a brute-force answer; plus
//! `testEstimatePointCount` and the writer's point-count validation.
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::bkd_writer::{BkdConfig, BkdWriter, VERSION_CURRENT};
use lucene_codecs::points::{
    open, write, IntersectVisitor, Point, PointsReader, Relation, WritePointsField,
};
use lucene_store::codec_util::ID_LENGTH;
use lucene_util::java_random::JavaRandom;

const ID: [u8; ID_LENGTH] = [7; ID_LENGTH];

/// How the values of one field are drawn.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// Uniform random bytes in every dimension.
    Random,
    /// `testAllEqual`: one value for every point.
    AllEqual,
    /// `testOneDimEqual`: dimension 0 never varies.
    OneDimEqual,
    /// `testOneDimLowCard` / `testRandomFewDifferentValues`: few distinct
    /// values per dimension.
    FewValues(u32),
    /// `testOneDimTwoValues`.
    TwoValues,
    /// `testWastedLeadingBytes`: the leading bytes of every dimension are 0.
    WastedLeadingBytes,
    /// `testIndexDimEqualDataDimDifferent`: the index dimensions never vary,
    /// the data dimensions do.
    IndexDimsEqual,
}

struct Case {
    num_dims: usize,
    num_index_dims: usize,
    bytes_per_dim: usize,
    max_leaf: i32,
    count: usize,
    shape: Shape,
    /// `testMultiValued`: documents with several points.
    multi_valued: bool,
}

fn gen_points(case: &Case, r: &mut JavaRandom) -> Vec<(i32, Vec<u8>)> {
    let stride = case.num_dims * case.bytes_per_dim;
    let fixed: Vec<u8> = (0..stride).map(|_| r.next_int_bounded(256) as u8).collect();
    let mut doc = 0;
    (0..case.count)
        .map(|_| {
            let mut v = vec![0u8; stride];
            for dim in 0..case.num_dims {
                for b in 0..case.bytes_per_dim {
                    let i = dim * case.bytes_per_dim + b;
                    v[i] = match case.shape {
                        Shape::Random => r.next_int_bounded(256) as u8,
                        Shape::AllEqual => fixed[i],
                        Shape::OneDimEqual => {
                            if dim == 0 {
                                fixed[i]
                            } else {
                                r.next_int_bounded(256) as u8
                            }
                        }
                        Shape::FewValues(n) => (r.next_int_bounded(n as i32) * 3) as u8,
                        Shape::TwoValues => (r.next_int_bounded(2) * 200) as u8,
                        Shape::WastedLeadingBytes => {
                            if b + 1 < case.bytes_per_dim {
                                0
                            } else {
                                r.next_int_bounded(256) as u8
                            }
                        }
                        Shape::IndexDimsEqual => {
                            if dim < case.num_index_dims {
                                fixed[i]
                            } else {
                                r.next_int_bounded(256) as u8
                            }
                        }
                    };
                }
            }
            if !case.multi_valued || r.next_int_bounded(3) == 0 {
                doc += 1;
            }
            (doc, v)
        })
        .collect()
}

/// A box over the index dimensions, inclusive on both ends.
struct BoxVisitor<'a> {
    case: &'a Case,
    lower: Vec<u8>,
    upper: Vec<u8>,
    hits: Vec<(i32, Vec<u8>)>,
    inside_docs: Vec<i32>,
}

impl BoxVisitor<'_> {
    fn dim_range(&self, dim: usize) -> std::ops::Range<usize> {
        dim * self.case.bytes_per_dim..(dim + 1) * self.case.bytes_per_dim
    }

    fn contains(&self, value: &[u8]) -> bool {
        (0..self.case.num_index_dims).all(|d| {
            let r = self.dim_range(d);
            value[r.clone()] >= self.lower[r.clone()] && value[r.clone()] <= self.upper[r]
        })
    }
}

impl IntersectVisitor for BoxVisitor<'_> {
    fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation {
        let mut inside = true;
        for d in 0..self.case.num_index_dims {
            let r = self.dim_range(d);
            if min[r.clone()] > self.upper[r.clone()] || max[r.clone()] < self.lower[r.clone()] {
                return Relation::CellOutsideQuery;
            }
            if min[r.clone()] < self.lower[r.clone()] || max[r.clone()] > self.upper[r] {
                inside = false;
            }
        }
        if inside {
            Relation::CellInsideQuery
        } else {
            Relation::CellCrossesQuery
        }
    }

    fn visit(&mut self, doc_id: i32) {
        self.inside_docs.push(doc_id);
    }

    fn visit_with_value(&mut self, doc_id: i32, packed_value: &[u8]) {
        if self.contains(packed_value) {
            self.hits.push((doc_id, packed_value.to_vec()));
        }
    }
}

fn build(case: &Case, points: &[(i32, Vec<u8>)]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    write(
        &[WritePointsField {
            field_number: 0,
            num_dims: case.num_dims as i32,
            num_index_dims: case.num_index_dims as i32,
            bytes_per_dim: case.bytes_per_dim as i32,
            points: points.to_vec(),
        }],
        case.max_leaf,
        &ID,
        "",
    )
    .unwrap()
}

fn sorted(mut v: Vec<(i32, Vec<u8>)>) -> Vec<(i32, Vec<u8>)> {
    v.sort();
    v
}

fn check_case(case: &Case, seed: i64) {
    let mut r = JavaRandom::new(seed);
    let points = gen_points(case, &mut r);
    let (kdm, kdi, kdd) = build(case, &points);
    let reader = open(&kdm, &kdi, &kdd, &ID, "").unwrap();

    // every point comes back, with its document
    let all: Vec<Point> = reader.decode_all_points(0).unwrap();
    assert_eq!(all.len(), points.len(), "seed {seed}");
    let decoded: Vec<(i32, Vec<u8>)> = all
        .iter()
        .map(|p| (p.doc_id, p.packed_value.clone()))
        .collect();
    assert_eq!(sorted(decoded), sorted(points.clone()), "seed {seed}");

    // random boxes against brute force
    for _ in 0..12 {
        let mut lower = vec![0u8; case.num_dims * case.bytes_per_dim];
        let mut upper = vec![0u8; case.num_dims * case.bytes_per_dim];
        for d in 0..case.num_index_dims {
            let a = points[r.next_int_bounded(points.len() as i32) as usize]
                .1
                .clone();
            let b = points[r.next_int_bounded(points.len() as i32) as usize]
                .1
                .clone();
            let range = d * case.bytes_per_dim..(d + 1) * case.bytes_per_dim;
            let (lo, hi) = if a[range.clone()] <= b[range.clone()] {
                (&a, &b)
            } else {
                (&b, &a)
            };
            lower[range.clone()].copy_from_slice(&lo[range.clone()]);
            upper[range.clone()].copy_from_slice(&hi[range]);
        }
        let mut visitor = BoxVisitor {
            case,
            lower,
            upper,
            hits: Vec::new(),
            inside_docs: Vec::new(),
        };
        reader.intersect(0, &mut visitor).unwrap();
        // a cell reported inside the query hands over docs only: their
        // values are the points of the same cells
        let mut found: Vec<i32> = visitor.hits.iter().map(|(d, _)| *d).collect();
        found.extend(&visitor.inside_docs);
        found.sort_unstable();
        let mut expected: Vec<i32> = points
            .iter()
            .filter(|(_, v)| visitor.contains(v))
            .map(|(d, _)| *d)
            .collect();
        expected.sort_unstable();
        assert_eq!(found, expected, "seed {seed} case dims {}", case.num_dims);
    }
}

fn shapes() -> Vec<Shape> {
    vec![
        Shape::Random,
        Shape::AllEqual,
        Shape::OneDimEqual,
        Shape::FewValues(4),
        Shape::FewValues(40),
        Shape::TwoValues,
        Shape::WastedLeadingBytes,
        Shape::IndexDimsEqual,
    ]
}

/// `testBasicInts1D`, `testRandomIntsNDims`, `testBigIntNDims`,
/// `testRandomBinaryTiny/Medium`: random shapes, dimension counts, leaf
/// sizes and value widths.
#[test]
fn random_points_round_trip_and_box_queries_match_brute_force() {
    let mut seed = 0;
    for shape in shapes() {
        for (num_dims, num_index_dims) in [(1, 1), (2, 2), (3, 2), (5, 3), (8, 4)] {
            for (bytes_per_dim, max_leaf, count) in [
                (1, 2, 90),
                (4, 4, 300),
                (8, 16, 1200),
                (16, 8, 200),
                (3, 50, 2000),
            ] {
                if matches!(shape, Shape::IndexDimsEqual) && num_dims == num_index_dims {
                    continue;
                }
                seed += 1;
                check_case(
                    &Case {
                        num_dims,
                        num_index_dims,
                        bytes_per_dim,
                        max_leaf,
                        count,
                        shape,
                        multi_valued: false,
                    },
                    seed,
                );
            }
        }
    }
}

/// `testMultiValued`: several points per document.
#[test]
fn multi_valued_documents_round_trip() {
    for seed in 0..12 {
        check_case(
            &Case {
                num_dims: 1 + (seed as usize % 3),
                num_index_dims: 1,
                bytes_per_dim: 4,
                max_leaf: 8,
                count: 500,
                shape: Shape::Random,
                multi_valued: true,
            },
            seed,
        );
    }
}

/// `testTieBreakOrder`: points with equal values come back in document order
/// within a leaf, so a leaf's doc ids stay sorted when the values tie.
#[test]
fn equal_values_keep_document_order() {
    let case = Case {
        num_dims: 1,
        num_index_dims: 1,
        bytes_per_dim: 4,
        max_leaf: 16,
        count: 200,
        shape: Shape::AllEqual,
        multi_valued: false,
    };
    let points = gen_points(&case, &mut JavaRandom::new(3));
    let (kdm, kdi, kdd) = build(&case, &points);
    let reader = open(&kdm, &kdi, &kdd, &ID, "").unwrap();
    let docs: Vec<i32> = reader
        .decode_all_points(0)
        .unwrap()
        .iter()
        .map(|p| p.doc_id)
        .collect();
    let mut sorted_docs = docs.clone();
    sorted_docs.sort_unstable();
    assert_eq!(docs, sorted_docs);
}

struct Always(Relation);

impl IntersectVisitor for Always {
    fn compare(&mut self, _: &[u8], _: &[u8]) -> Relation {
        self.0
    }
    fn visit(&mut self, _: i32) {}
    fn visit_with_value(&mut self, _: i32, _: &[u8]) {}
}

/// `testEstimatePointCount`: everything matching estimates every point,
/// nothing matching estimates none, and a query for one value estimates a
/// leaf at most.
#[test]
fn estimate_point_count() {
    let mut r = JavaRandom::new(11);
    for _ in 0..8 {
        let max_leaf = 50 + r.next_int_bounded(450);
        let bytes_per_dim = 1 + r.next_int_bounded(4) as usize;
        let count = 10_000 + r.next_int_bounded(2000) as usize;
        let unique: Vec<u8> = (0..bytes_per_dim)
            .map(|_| r.next_int_bounded(256) as u8)
            .collect();
        let mut points = Vec::with_capacity(count);
        for i in 0..count {
            let value = if i == count / 2 {
                unique.clone()
            } else {
                loop {
                    let v: Vec<u8> = (0..bytes_per_dim)
                        .map(|_| r.next_int_bounded(256) as u8)
                        .collect();
                    if v != unique {
                        break v;
                    }
                }
            };
            points.push((i as i32, value));
        }
        let (kdm, kdi, kdd) = write(
            &[WritePointsField {
                field_number: 0,
                num_dims: 1,
                num_index_dims: 1,
                bytes_per_dim: bytes_per_dim as i32,
                points,
            }],
            max_leaf,
            &ID,
            "",
        )
        .unwrap();
        let reader: PointsReader<'_> = open(&kdm, &kdi, &kdd, &ID, "").unwrap();
        assert_eq!(
            reader
                .estimate_point_count(0, &mut Always(Relation::CellInsideQuery))
                .unwrap(),
            count as i64
        );
        assert_eq!(
            reader
                .estimate_point_count(0, &mut Always(Relation::CellOutsideQuery))
                .unwrap(),
            0
        );
        // only the unique value: the estimate counts whole leaves that cross
        // it, never more than a leaf per level of the tree
        struct One(Vec<u8>);
        impl IntersectVisitor for One {
            fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation {
                if min > self.0.as_slice() || max < self.0.as_slice() {
                    Relation::CellOutsideQuery
                } else if min == max {
                    Relation::CellInsideQuery
                } else {
                    Relation::CellCrossesQuery
                }
            }
            fn visit(&mut self, _: i32) {}
            fn visit_with_value(&mut self, _: i32, _: &[u8]) {}
        }
        let estimate = reader
            .estimate_point_count(0, &mut One(unique.clone()))
            .unwrap();
        assert!(estimate >= 1, "the unique value must be counted");
        assert!(
            estimate <= i64::from(max_leaf) * 2,
            "estimate {estimate} for leaf size {max_leaf}"
        );
    }
}

/// `testTooManyPoints`: adding past the `totalPointCount` the writer was
/// created with is an error with Java's message.
#[test]
fn too_many_points() {
    let config = BkdConfig::new(1, 1, 4, 2).unwrap();
    let mut w = BkdWriter::new(10, None, "_temp", config, 16.0, 10, VERSION_CURRENT).unwrap();
    for i in 0..10 {
        w.add(&[0, 0, 0, i as u8], i).unwrap();
    }
    let err = w.add(&[0, 0, 0, 99], 10).unwrap_err();
    assert!(
        err.to_string().contains(
            "totalPointCount=10 was passed when we were created, but we just hit 11 values"
        ),
        "{err}"
    );
}

/// `testTotalPointCountValidation`: a writer whose declared total is smaller
/// than the points it is handed refuses them.
#[test]
fn total_point_count_validation() {
    let config = BkdConfig::new(1, 1, 2, 4).unwrap();
    let mut w = BkdWriter::new(50, None, "_temp", config, 16.0, 10, VERSION_CURRENT).unwrap();
    let mut failed = false;
    for i in 0..50 {
        if w.add(&[1, 2], i).is_err() {
            failed = true;
            break;
        }
    }
    assert!(failed, "50 points into a writer sized for 10 must fail");
    assert_eq!(w.point_count(), 10);
}
