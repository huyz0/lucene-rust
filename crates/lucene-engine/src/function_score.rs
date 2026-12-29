//! OpenSearch's `function_score`
//! (`org.opensearch.common.lucene.search.function.FunctionScoreQuery`,
//! OpenSearch 3.8.0) as node `24` of the query tree ([`crate::nodes`]).
//!
//! OpenSearch's query is not Lucene's `FunctionScoreQuery`: it combines the
//! sub-query's score with its functions' in its own `double` arithmetic
//! (`FunctionFactorScorer.computeScore`, `CombineFunction.combine`). It runs
//! here as the ported Lucene [`FunctionScoreQuery`] around a values source
//! ([`OpenSearchFunctionScore`]) that computes exactly that arithmetic and
//! hands back the combined `float` widened to `double` -- which Lucene's
//! scorer (`(float) (boost * value)` with the boost `1`) narrows back to the
//! same bits. OpenSearch passes a weight's boost to its sub-query's weight
//! only: the source says so ([`DoubleValuesSource::boosts_wrapped_query`]),
//! and the scorer hands every boost from above -- a `BoostQuery`, a boosted
//! `bool`, `dis_max` or `nested` -- to the sub-query instead.
//!
//! **Not bit-exact by construction**: `field_value_factor`'s `log`/`log1p`/
//! `ln`/`ln1p`/`ln2p` and the decays' `exp` are libm's here and HotSpot's
//! `Math` intrinsics in OpenSearch, which Java allows to differ from the
//! correctly rounded result by one ulp (`StrictMath` would not, but
//! OpenSearch calls `Math`). A one-ulp `double` difference rarely survives
//! the final `(float)` cast; every value the tests compared was equal, but a
//! last-bit difference stays possible.
//!
//! What OpenSearch throws on -- a missing field value without `missing`, a
//! negative field-value score, a negative or `NaN` final score -- is a search
//! error here, so the query re-runs on Lucene and fails there as it would.
//! A node holding a Painless script function (tag `5`) never re-runs: those
//! errors carry the plugin's markers and fail the search as OpenSearch's
//! own exceptions, like the script's.
//!
//! The node, after its kind byte:
//!
//! | field | layout |
//! |---|---|
//! | `combine` | `u8`, `CombineFunction`'s ordinal: `0` multiply, `1` replace, `2` sum, `3` avg, `4` min, `5` max |
//! | `score_mode` | `u8`, `FunctionScoreQuery.ScoreMode`'s ordinal: `0` first, `1` avg, `2` max, `3` sum, `4` min, `5` multiply |
//! | `max_boost` | `f32` |
//! | sub-query | a node |
//! | `count` | `i32` (at least 1), then per function `has_filter: u8`, the filter (a node) when set, and the function ([`decode_function`]) |

use std::sync::Arc;

use lucene_search::extended_query::ExtendedQuery;
use lucene_search::function::FunctionScoreQuery;
use lucene_search::identity::Identity;
use lucene_search::query::Clause;
use lucene_search::reader::doc_values::{get_sorted_numeric, get_sorted_set};
use lucene_search::reader::{SortedNumericDocValues, SortedSetDocValues};
use lucene_search::values_source::{
    BoxDoubleValues, DoubleValues, DoubleValuesSource, ValuesContext,
};
use lucene_search::{Error, Result};

use crate::clauses::check_clause_count;
use crate::nodes::invalid;
use crate::painless_score::{opensearch_error, score_error, LeafScript, ScriptFunction};
use crate::query_blob::{decode_node, hex, Cursor};
use crate::status::Status;
use lucene_painless::number::double_to_string;
use lucene_util::geo::GeoEncodingUtils;

/// `CombineFunction`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Combine {
    Multiply,
    Replace,
    Sum,
    Avg,
    Min,
    Max,
}

impl Combine {
    /// `combine(queryScore, funcScore, maxBoost)`.
    pub fn combine(self, query: f64, func: f64, max_boost: f64) -> f32 {
        let f = java_min(func, max_boost);
        (match self {
            Combine::Multiply => query * f,
            Combine::Replace => f,
            Combine::Sum => query + f,
            Combine::Avg => (f + query) / 2.0,
            Combine::Min => java_min(query, f),
            Combine::Max => java_max(query, f),
        }) as f32
    }
}

/// `Math.min` over doubles: `NaN` if either is, and `-0.0` below `0.0`.
pub fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() {
            a
        } else {
            b
        }
    } else {
        a.min(b)
    }
}

/// `Math.max` over doubles.
pub fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() {
            b
        } else {
            a
        }
    } else {
        a.max(b)
    }
}

/// `FunctionScoreQuery.ScoreMode`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScoreMode {
    First,
    Avg,
    Max,
    Sum,
    Min,
    Multiply,
}

/// How a numeric field's sorted-numeric longs read as doubles
/// (`IndexNumericFieldData.load(ctx).getDoubleValues()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Numeric {
    /// An integral type or a date: `(double) v`.
    Long,
    /// `double`: `NumericUtils.sortableLongToDouble`.
    Double,
    /// `float`: `NumericUtils.sortableIntToFloat`, widened.
    Float,
    /// `half_float`: `HalfFloatPoint.sortableShortToHalfFloat`, widened.
    HalfFloat,
    /// `unsigned_long`: the long's bits as an unsigned number
    /// (`Numbers.unsignedLongToDouble`).
    UnsignedLong,
    /// `date_nanos`: the nanoseconds as milliseconds (`DateUtils.toMilliSeconds`).
    Nanos,
    /// `scaled_float`: the long times the inverse of the scaling factor
    /// (`1d / scalingFactor`, the field data's own).
    Scaled(f64),
}

impl Numeric {
    pub fn decode(self, v: i64) -> f64 {
        match self {
            Numeric::Long => v as f64,
            Numeric::Double => f64::from_bits((v ^ ((v >> 63) & i64::MAX)) as u64),
            Numeric::Float => {
                let i = v as i32;
                f64::from(f32::from_bits((i ^ ((i >> 31) & i32::MAX)) as u32))
            }
            Numeric::HalfFloat => {
                // `sortableShortToHalfFloat((short) v)`, then `Float.float16ToFloat`.
                let bits = v as i16;
                f64::from(half_to_f32((bits ^ ((bits >> 15) & 0x7fff)) as u16))
            }
            Numeric::UnsignedLong => {
                if v >= 0 {
                    v as f64
                } else {
                    // `(double) ((v >>> 1) | (v & 1)) * 2.0`: round to odd, then double.
                    let u = v as u64;
                    ((u >> 1) | (u & 1)) as i64 as f64 * 2.0
                }
            }
            Numeric::Nanos => v.div_euclid(1_000_000) as f64,
            Numeric::Scaled(inverse) => v as f64 * inverse,
        }
    }

    /// The text `FieldData.toString` makes of the value `v` reads as (what
    /// `random_score` hashes): `Long.toString` of an integral value, an
    /// unsigned one in decimal, `Double.toString` of a floating one's double.
    pub fn text(self, v: i64) -> String {
        match self {
            Numeric::Long => v.to_string(),
            Numeric::Nanos => v.div_euclid(1_000_000).to_string(),
            Numeric::UnsignedLong => (v as u64).to_string(),
            _ => double_to_string(self.decode(v)),
        }
    }
}

/// `Float.float16ToFloat`: an IEEE half as a float.
fn half_to_f32(h: u16) -> f32 {
    let sign = u32::from(h >> 15) << 31;
    let exp = u32::from((h >> 10) & 0x1f);
    let frac = u32::from(h & 0x3ff);
    let bits = match (exp, frac) {
        (0, 0) => sign,
        (0, f) => {
            // A subnormal: normalise it.
            let shift = f.leading_zeros().saturating_sub(21);
            let f = (f << shift) & 0x3ff;
            sign | (113u32.saturating_sub(shift) << 23) | (f << 13)
        }
        (0x1f, f) => sign | 0x7f80_0000 | (f << 13),
        (e, f) => sign | (e.wrapping_add(112) << 23) | (f << 13),
    };
    f32::from_bits(bits)
}

/// `FieldValueFactorFunction.Modifier`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modifier {
    None,
    Log,
    Log1p,
    Log2p,
    Ln,
    Ln1p,
    Ln2p,
    Square,
    Sqrt,
    Reciprocal,
}

impl Modifier {
    pub fn apply(self, n: f64) -> f64 {
        match self {
            Modifier::None => n,
            Modifier::Log => n.log10(),
            Modifier::Log1p => (n + 1.0).log10(),
            Modifier::Log2p => (n + 2.0).log10(),
            Modifier::Ln => n.ln(),
            Modifier::Ln1p => n.ln_1p(),
            Modifier::Ln2p => (n + 1.0).ln_1p(),
            // `Math.pow(n, 2)`: HotSpot computes it as `n * n`.
            Modifier::Square => n * n,
            Modifier::Sqrt => n.sqrt(),
            Modifier::Reciprocal => 1.0 / n,
        }
    }
}

/// The decay functions' `DecayFunction.evaluate(value, scale)`, `scale`
/// already `processScale`d (OpenSearch keeps it so).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decay {
    Gauss,
    Exp,
    Linear,
}

impl Decay {
    pub fn evaluate(self, value: f64, scale: f64) -> f64 {
        match self {
            // `Math.exp(0.5 * Math.pow(value, 2.0) / scale)`.
            Decay::Gauss => (0.5 * (value * value) / scale).exp(),
            Decay::Exp => (scale * value).exp(),
            Decay::Linear => java_max(0.0, (scale - value) / scale),
        }
    }
}

/// `MultiValueMode`, over a document's sorted distances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MultiValue {
    Sum,
    Avg,
    Median,
    Min,
    Max,
}

impl MultiValue {
    pub fn pick(self, sorted: &[f64]) -> f64 {
        let n = sorted.len();
        match self {
            MultiValue::Sum => sorted.iter().fold(0.0, |t, v| t + v),
            MultiValue::Avg => sorted.iter().fold(0.0, |t, v| t + v) / n as f64,
            MultiValue::Median if n.is_multiple_of(2) => {
                let hi = n / 2;
                (sorted[hi.saturating_sub(1)] + sorted[hi]) / 2.0
            }
            MultiValue::Median => sorted[n.saturating_sub(1) / 2],
            MultiValue::Min => sorted[0],
            MultiValue::Max => sorted[n.saturating_sub(1)],
        }
    }
}

/// Where `random_score` hashes from.
#[derive(Debug, Clone, PartialEq)]
pub enum RandomField {
    /// No field: the document's index-wide ID.
    DocId,
    /// The `_id` field data: the document's `_id` term, as the index encodes it.
    Id,
    /// A keyword's first (smallest) term.
    Keyword(String),
    /// A numeric, boolean or date field: its values as `FieldData.toString`
    /// prints them ([`Numeric::text`]), the bytewise smallest string hashed
    /// (it sorts them as bytes).
    Numeric(String, Numeric),
}

/// One `ScoreFunction`.
#[derive(Debug, Clone, PartialEq)]
pub enum Function {
    /// `WeightFactorFunction`'s `ScoreOne`: `1`.
    One,
    /// `WeightFactorFunction`: the inner function times `weight`.
    Weight { weight: f32, inner: Box<Function> },
    /// `FieldValueFactorFunction`.
    FieldValue {
        field: String,
        /// The field as the request names it (an alias's own name), in
        /// errors.
        name: String,
        numeric: Numeric,
        factor: f32,
        modifier: Modifier,
        missing: Option<f64>,
    },
    /// `RandomScoreFunction`, its seed already salted.
    Random {
        salted_seed: i32,
        field: RandomField,
    },
    /// `DecayFunctionBuilder.NumericFieldDataScoreFunction`.
    Decay {
        decay: Decay,
        field: String,
        numeric: Numeric,
        origin: f64,
        scale: f64,
        offset: f64,
        mode: MultiValue,
    },
    /// `DecayFunctionBuilder.GeoFieldDataScoreFunction`: the distance in
    /// meters (`SloppyMath.haversinMeters`) from the origin to each
    /// `geo_point` value.
    GeoDecay {
        decay: Decay,
        field: String,
        origin_lat: f64,
        origin_lon: f64,
        scale: f64,
        offset: f64,
        mode: MultiValue,
    },
    /// `ScriptScoreFunction` over a Painless script the native runtime runs.
    Script(Arc<ScriptFunction>),
}

impl Function {
    /// `getWeight()`.
    pub fn weight(&self) -> f32 {
        match self {
            Function::Weight { weight, .. } => *weight,
            _ => 1.0,
        }
    }

    pub fn fields<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Function::Weight { inner, .. } => inner.fields(out),
            Function::FieldValue { field, .. }
            | Function::Decay { field, .. }
            | Function::GeoDecay { field, .. } => out.push(field),
            Function::Random {
                field: RandomField::Keyword(f) | RandomField::Numeric(f, _),
                ..
            } => out.push(f),
            Function::Script(s) => out.extend(s.fields()),
            Function::One | Function::Random { .. } => {}
        }
    }

    /// Where the scripts it is or wraps have their run numbers.
    pub fn script_ids(&self, out: &mut Vec<usize>) {
        match self {
            Function::Weight { inner, .. } => inner.script_ids(out),
            Function::Script(s) => out.push(s.script_id_at()),
            _ => {}
        }
    }

    /// Whether this is or wraps a script.
    pub fn scripted(&self) -> bool {
        match self {
            Function::Weight { inner, .. } => inner.scripted(),
            Function::Script(_) => true,
            _ => false,
        }
    }

    /// `needsScores()`: a script that reads `_score`.
    pub fn needs_score(&self) -> bool {
        match self {
            Function::Weight { inner, .. } => inner.needs_score(),
            Function::Script(s) => s.needs_score(),
            _ => false,
        }
    }
}

pub const FUNCTION_ONE: u8 = 0;
pub const FUNCTION_WEIGHT: u8 = 1;
pub const FUNCTION_FIELD_VALUE: u8 = 2;
pub const FUNCTION_RANDOM: u8 = 3;
pub const FUNCTION_DECAY: u8 = 4;
pub const FUNCTION_SCRIPT: u8 = 5;
pub const FUNCTION_GEO_DECAY: u8 = 6;

/// The node (kind `24`, its byte read at `start`).
pub fn decode(
    c: &mut Cursor<'_>,
    start: usize,
    depth: usize,
    nodes: &mut usize,
) -> std::result::Result<Clause, Status> {
    let combine = match c.u8()? {
        0 => Combine::Multiply,
        1 => Combine::Replace,
        2 => Combine::Sum,
        3 => Combine::Avg,
        4 => Combine::Min,
        5 => Combine::Max,
        other => {
            return Err(invalid(format!(
                "query tree: unknown boost mode {other} (expected 0..=5)"
            )))
        }
    };
    let score_mode = match c.u8()? {
        0 => ScoreMode::First,
        1 => ScoreMode::Avg,
        2 => ScoreMode::Max,
        3 => ScoreMode::Sum,
        4 => ScoreMode::Min,
        5 => ScoreMode::Multiply,
        other => {
            return Err(invalid(format!(
                "query tree: unknown function score mode {other} (expected 0..=5)"
            )))
        }
    };
    let max_boost = f32::from_bits(c.i32()? as u32);
    let sub = decode_node(c, depth.saturating_add(1), nodes)?;
    let n = c.length()?;
    if n == 0 {
        return Err(invalid("query tree: a function score without functions"));
    }
    check_clause_count(nodes.saturating_add(n))?;
    let mut functions = Vec::new();
    for _ in 0..n {
        *nodes = nodes.saturating_add(1);
        let filter = match c.u8()? {
            0 => None,
            _ => Some(decode_node(c, depth.saturating_add(1), nodes)?),
        };
        functions.push(Filtered {
            source: filter
                .as_ref()
                .map(|f| lucene_search::values_source::from_clause(f.clone())),
            filter,
            function: decode_function(c, 0)?,
        });
    }
    let scripted = functions.iter().any(|f| f.function.scripted());
    // The node's bytes, without its scripts' run numbers: two equal
    // functions compare equal wherever they sit in the request.
    let mut key = c.since(start).to_vec();
    let mut ids = Vec::new();
    for f in &functions {
        f.function.script_ids(&mut ids);
    }
    for at in ids {
        if let Some(from) = at.checked_sub(start) {
            if let Some(word) = key.get_mut(from..from.saturating_add(4)) {
                word.fill(0);
            }
        }
    }
    let needs_sub =
        combine != Combine::Replace || functions.iter().any(|f| f.function.needs_score());
    let source = OpenSearchFunctionScore {
        combine,
        score_mode,
        max_boost,
        functions,
        scripted,
        needs_sub,
        key: hex(&key),
    };
    Ok(Clause::Extended(Box::new(ExtendedQuery::FunctionScore(
        FunctionScoreQuery::new(sub, Arc::new(source)),
    ))))
}

pub fn field(c: &mut Cursor<'_>) -> std::result::Result<String, Status> {
    Ok(std::str::from_utf8(c.bytes()?)
        .map_err(|_| Status::InvalidUtf8)?
        .to_string())
}

pub fn numeric(c: &mut Cursor<'_>) -> std::result::Result<Numeric, Status> {
    Ok(match c.u8()? {
        0 => Numeric::Long,
        1 => Numeric::Double,
        2 => Numeric::Float,
        3 => Numeric::HalfFloat,
        4 => Numeric::UnsignedLong,
        5 => Numeric::Nanos,
        6 => Numeric::Scaled(c.f64()?),
        other => {
            return Err(invalid(format!(
                "query tree: unknown numeric field type {other} (expected 0..=6)"
            )))
        }
    })
}

fn decay(c: &mut Cursor<'_>) -> std::result::Result<Decay, Status> {
    Ok(match c.u8()? {
        0 => Decay::Gauss,
        1 => Decay::Exp,
        2 => Decay::Linear,
        other => {
            return Err(invalid(format!(
                "query tree: unknown decay function {other} (expected 0..=3)"
            )))
        }
    })
}

fn multi_value(c: &mut Cursor<'_>) -> std::result::Result<MultiValue, Status> {
    Ok(match c.u8()? {
        0 => MultiValue::Sum,
        1 => MultiValue::Avg,
        2 => MultiValue::Median,
        3 => MultiValue::Min,
        4 => MultiValue::Max,
        other => {
            return Err(invalid(format!(
                "query tree: unknown multi-value mode {other} (expected 0..=4)"
            )))
        }
    })
}

/// One function, a tag and its fields:
///
/// | tag | layout | OpenSearch |
/// |---|---|---|
/// | `0` | nothing | `ScoreOne` (`weight` alone) |
/// | `1` | `weight: f32`, the inner function (not another weight) | `WeightFactorFunction` |
/// | `2` | `field` (its doc values), `name` (the requested name, in errors), `numeric: u8` (`0` long, `1` double, `2` float, `3` half float, `4` unsigned long, `5` date nanos, `6` scaled float and then the inverse scaling factor, an `f64`), `factor: f32`, `modifier: u8` (`Modifier`'s ordinal), `has_missing: u8`, `missing: f64` | `FieldValueFactorFunction` |
/// | `3` | `salted_seed: i32`, `kind: u8` (`0` doc ID, `1` keyword + `field`, `2` numeric + `field` and a `numeric` as in tag `2`) | `RandomScoreFunction` |
/// | `4` | `decay: u8` (`0` gauss, `1` exp, `2` linear), `field`, `numeric: u8`, `origin`, `scale` (processed), `offset` (`f64`), `mode: u8` (`MultiValueMode`'s ordinal) | a numeric or date decay function |
/// | `5` | a Painless score script, checked ([`ScriptFunction::decode`]) | `ScriptScoreFunction` |
/// | `6` | `decay: u8`, `field`, `origin_lat`, `origin_lon`, `scale` (processed), `offset` (`f64`), `mode: u8` | a `geo_point` decay function |
pub fn decode_function(c: &mut Cursor<'_>, depth: usize) -> std::result::Result<Function, Status> {
    Ok(match c.u8()? {
        FUNCTION_ONE => Function::One,
        FUNCTION_WEIGHT if depth == 0 => {
            let weight = f32::from_bits(c.i32()? as u32);
            Function::Weight {
                weight,
                inner: Box::new(decode_function(c, depth.saturating_add(1))?),
            }
        }
        FUNCTION_FIELD_VALUE => {
            let field = field(c)?;
            let name = self::field(c)?;
            let numeric = numeric(c)?;
            let factor = f32::from_bits(c.i32()? as u32);
            let modifier = match c.u8()? {
                0 => Modifier::None,
                1 => Modifier::Log,
                2 => Modifier::Log1p,
                3 => Modifier::Log2p,
                4 => Modifier::Ln,
                5 => Modifier::Ln1p,
                6 => Modifier::Ln2p,
                7 => Modifier::Square,
                8 => Modifier::Sqrt,
                9 => Modifier::Reciprocal,
                other => {
                    return Err(invalid(format!(
                        "query tree: unknown field value modifier {other} (expected 0..=9)"
                    )))
                }
            };
            let has_missing = c.u8()? != 0;
            let missing = c.f64()?;
            Function::FieldValue {
                field,
                name,
                numeric,
                factor,
                modifier,
                missing: has_missing.then_some(missing),
            }
        }
        FUNCTION_RANDOM => {
            let salted_seed = c.i32()?;
            let field = match c.u8()? {
                0 => RandomField::DocId,
                1 => RandomField::Keyword(field(c)?),
                2 => {
                    let field = field(c)?;
                    RandomField::Numeric(field, numeric(c)?)
                }
                3 => RandomField::Id,
                other => {
                    return Err(invalid(format!(
                        "query tree: unknown random score field kind {other} (expected 0..=3)"
                    )))
                }
            };
            Function::Random { salted_seed, field }
        }
        FUNCTION_DECAY => {
            let decay = decay(c)?;
            let field = field(c)?;
            let numeric = numeric(c)?;
            let (origin, scale, offset) = (c.f64()?, c.f64()?, c.f64()?);
            let mode = multi_value(c)?;
            Function::Decay {
                decay,
                field,
                numeric,
                origin,
                scale,
                offset,
                mode,
            }
        }
        FUNCTION_GEO_DECAY => {
            let decay = decay(c)?;
            let field = field(c)?;
            let (origin_lat, origin_lon, scale, offset) = (c.f64()?, c.f64()?, c.f64()?, c.f64()?);
            let mode = multi_value(c)?;
            Function::GeoDecay {
                decay,
                field,
                origin_lat,
                origin_lon,
                scale,
                offset,
                mode,
            }
        }
        FUNCTION_SCRIPT => Function::Script(Arc::new(ScriptFunction::decode(c)?)),
        other => {
            return Err(invalid(format!(
                "query tree: unknown score function {other} at depth {depth}"
            )))
        }
    })
}

/// The queries an extended clause runs beside its children: a function
/// score's filters.
pub fn queries(e: &ExtendedQuery) -> Vec<&Clause> {
    match e {
        ExtendedQuery::FunctionScore(q) => q.source.queries(),
        _ => Vec::new(),
    }
}

/// A function and the filter it applies under (`FilterScoreFunction`).
pub struct Filtered {
    pub filter: Option<Clause>,
    /// The filter's matches (`from_clause`): a document is in the filter where
    /// this has a value.
    pub source: Option<Arc<dyn DoubleValuesSource>>,
    pub function: Function,
}

/// OpenSearch's `FunctionFactorScorer.score()` as a values source over the
/// sub-query's scores.
pub struct OpenSearchFunctionScore {
    pub combine: Combine,
    pub score_mode: ScoreMode,
    pub max_boost: f32,
    pub functions: Vec<Filtered>,
    /// Whether a function runs a script: the node's own errors then fail the
    /// search as OpenSearch's do instead of running it again in Java.
    pub scripted: bool,
    /// `subQueryScoreMode` needs scores: the combine reads the sub-query's
    /// score, or a script reads `_score`.
    pub needs_sub: bool,
    /// The node's bytes, hex: the source's identity.
    pub key: String,
}

// For a small sum of filtered constants, carry one bit per function per
// document. Each mask indexes the sum in function order (including the
// score factor of one when all matching weights are zero).
struct WeightSums {
    masks: Vec<u8>,
    sums: Vec<f64>,
    capped: Vec<f64>,
}
impl WeightSums {
    fn build(
        source: &OpenSearchFunctionScore,
        ctx: &ValuesContext<'_>,
        max: i32,
    ) -> Result<Option<Self>> {
        if source.score_mode != ScoreMode::Sum
            || !(2..=8).contains(&source.functions.len())
            || !(1..=4_194_304).contains(&max)
        {
            return Ok(None);
        }
        let mut masks = vec![0u8; max as usize];
        let mut sums = vec![0.0];
        for (i, f) in source.functions.iter().enumerate() {
            let Function::Weight { inner, weight } = &f.function else {
                return Ok(None);
            };
            if !matches!(**inner, Function::One) {
                return Ok(None);
            }
            let Some(filter) = &f.filter else {
                return Ok(None);
            };
            let simple = match filter {
                Clause::Term(_) | Clause::PointsRange(_) => true,
                Clause::Extended(q) => matches!(
                    **q,
                    ExtendedQuery::PointRange(_) | ExtendedQuery::IndexOrDocValues(_)
                ),
                _ => false,
            };
            if !simple {
                return Ok(None);
            }
            let Some(words) = ctx.filter_words(filter)? else {
                return Ok(None);
            };
            for (chunk, mut word) in masks.chunks_mut(64).zip(words) {
                while word != 0 {
                    if let Some(m) = chunk.get_mut(word.trailing_zeros() as usize) {
                        *m |= 1 << i
                    }
                    word &= word.wrapping_sub(1);
                }
            }
            for j in 0..sums.len() {
                sums.push(sums[j] + f64::from(*weight))
            }
        }
        for s in &mut sums {
            if *s == 0.0 {
                *s = 1.0
            }
        }
        // The clamp depends only on the function mask and request.
        let capped = sums
            .iter()
            .map(|&v| java_min(v, f64::from(source.max_boost)))
            .collect();
        Ok(Some(Self {
            masks,
            sums,
            capped,
        }))
    }
}

impl DoubleValuesSource for OpenSearchFunctionScore {
    fn get_values<'c>(
        &self,
        ctx: &ValuesContext<'c>,
        leaf: usize,
        scores: Option<BoxDoubleValues<'c>>,
    ) -> Result<BoxDoubleValues<'c>> {
        let reader = ctx.leaf_reader(leaf)?;
        let weights_by_doc = WeightSums::build(self, ctx, reader.max_doc)?;
        let mut functions = Vec::new();
        for f in self.functions.iter().filter(|_| weights_by_doc.is_none()) {
            let filter = match &f.source {
                Some(s) => Some(s.get_values(ctx, leaf, None)?),
                None => None,
            };
            functions.push((filter, LeafFunction::new(&f.function, ctx, leaf, reader)?));
        }
        Ok(Box::new(FunctionScoreValues {
            weights_by_doc,
            scripted: self.scripted,
            needs_sub: self.needs_sub,
            combine: self.combine,
            score_mode: self.score_mode,
            max_boost: self.max_boost,
            weights: self.functions.iter().map(|f| f.function.weight()).collect(),
            scores,
            functions,
            value: 0.0,
        }))
    }

    /// `subQueryScoreMode`: the sub-query scores unless the functions'
    /// score replaces it and no script reads `_score`.
    fn needs_scores(&self) -> bool {
        self.needs_sub
    }

    fn is_cacheable(&self, ctx: &ValuesContext<'_>, leaf: usize) -> bool {
        let mut fields = Vec::new();
        for f in &self.functions {
            f.function.fields(&mut fields);
        }
        fields
            .into_iter()
            .all(|f| lucene_search::values_source::doc_values_cacheable(ctx, leaf, f))
    }

    fn describe(&self) -> String {
        format!("opensearch_function_score({})", self.key)
    }

    fn identity(&self, id: &mut Identity) {
        id.of_type::<Self>().text(&self.key);
    }

    /// `createWeight` passes its boost to `subQuery.createWeight`: under
    /// any boosted ancestor the sub-query's score is boosted, the combined
    /// score is not (and `replace` ignores it).
    fn boosts_wrapped_query(&self) -> bool {
        true
    }

    fn queries(&self) -> Vec<&Clause> {
        self.functions
            .iter()
            .filter_map(|f| f.filter.as_ref())
            .collect()
    }
}

/// One function's per-leaf state.
pub enum LeafFunction<'c> {
    One,
    Weight(f32, Box<LeafFunction<'c>>),
    FieldValue {
        values: Box<dyn SortedNumericDocValues + 'c>,
        field: String,
        numeric: Numeric,
        factor: f32,
        modifier: Modifier,
        missing: Option<f64>,
    },
    RandomDoc {
        doc_base: i32,
        salted_seed: i32,
    },
    RandomKeyword {
        values: Box<dyn SortedSetDocValues + 'c>,
        salted_seed: i32,
    },
    RandomId {
        run: lucene_search::directory_reader::StoredRun<'c>,
        /// The stored `_id` and its decoded text, reused from one document to the next.
        raw: Vec<u8>,
        text: Vec<u8>,
        field_number: Option<i32>,
        salted_seed: i32,
    },
    RandomNumeric {
        values: Box<dyn SortedNumericDocValues + 'c>,
        numeric: Numeric,
        salted_seed: i32,
    },
    Decay {
        values: Box<dyn SortedNumericDocValues + 'c>,
        decay: Decay,
        numeric: Numeric,
        origin: f64,
        scale: f64,
        offset: f64,
        mode: MultiValue,
        distances: Vec<f64>,
    },
    GeoDecay {
        values: Box<dyn SortedNumericDocValues + 'c>,
        decay: Decay,
        origin_lat: f64,
        origin_lon: f64,
        scale: f64,
        offset: f64,
        mode: MultiValue,
        distances: Vec<f64>,
    },
    Script(Box<LeafScript<'c>>),
}

impl<'c> LeafFunction<'c> {
    pub fn new(
        f: &Function,
        ctx: &ValuesContext<'c>,
        leaf: usize,
        reader: &'c lucene_search::directory_reader::SegmentReader,
    ) -> Result<Self> {
        Ok(match f {
            Function::One => LeafFunction::One,
            Function::Weight { weight, inner } => LeafFunction::Weight(
                *weight,
                Box::new(LeafFunction::new(inner, ctx, leaf, reader)?),
            ),
            Function::Script(s) => LeafFunction::Script(Box::new(s.leaf(ctx, leaf)?)),
            Function::FieldValue {
                field,
                name,
                numeric,
                factor,
                modifier,
                missing,
            } => LeafFunction::FieldValue {
                values: get_sorted_numeric(reader, field)?,
                field: name.clone(),
                numeric: *numeric,
                factor: *factor,
                modifier: *modifier,
                missing: *missing,
            },
            Function::Random {
                salted_seed,
                field: RandomField::DocId,
            } => LeafFunction::RandomDoc {
                doc_base: reader.doc_base,
                salted_seed: *salted_seed,
            },
            Function::Random {
                salted_seed,
                field: RandomField::Id,
            } => LeafFunction::RandomId {
                run: reader.stored_run(),
                raw: Vec::new(),
                text: Vec::new(),
                field_number: reader
                    .field_infos()
                    .field_by_name(crate::writer::ID_FIELD)
                    .map(|i| i.number),
                salted_seed: *salted_seed,
            },
            Function::Random {
                salted_seed,
                field: RandomField::Keyword(field),
            } => LeafFunction::RandomKeyword {
                values: get_sorted_set(reader, field)?,
                salted_seed: *salted_seed,
            },
            Function::Random {
                salted_seed,
                field: RandomField::Numeric(field, numeric),
            } => LeafFunction::RandomNumeric {
                values: get_sorted_numeric(reader, field)?,
                numeric: *numeric,
                salted_seed: *salted_seed,
            },
            Function::Decay {
                decay,
                field,
                numeric,
                origin,
                scale,
                offset,
                mode,
            } => LeafFunction::Decay {
                values: get_sorted_numeric(reader, field)?,
                decay: *decay,
                numeric: *numeric,
                origin: *origin,
                scale: *scale,
                offset: *offset,
                mode: *mode,
                distances: Vec::new(),
            },
            Function::GeoDecay {
                decay,
                field,
                origin_lat,
                origin_lon,
                scale,
                offset,
                mode,
            } => LeafFunction::GeoDecay {
                values: get_sorted_numeric(reader, field)?,
                decay: *decay,
                origin_lat: *origin_lat,
                origin_lon: *origin_lon,
                scale: *scale,
                offset: *offset,
                mode: *mode,
                distances: Vec::new(),
            },
        })
    }

    /// `LeafScoreFunction.score(docId, subQueryScore)`; `scripted` as the
    /// node's.
    pub fn score(&mut self, doc: i32, sub: f32, scripted: bool) -> Result<f64> {
        Ok(match self {
            LeafFunction::One => 1.0,
            LeafFunction::Weight(w, inner) => inner.score(doc, sub, scripted)? * f64::from(*w),
            LeafFunction::Script(s) => s.score(doc, sub)?,
            LeafFunction::FieldValue {
                values,
                field,
                numeric,
                factor,
                modifier,
                missing,
            } => {
                let value = if values.advance_exact(doc)? {
                    numeric.decode(values.next_value()?)
                } else if let Some(m) = missing {
                    *m
                } else if scripted {
                    return Err(opensearch_error(format!(
                        "Missing value for field [{field}]"
                    )));
                } else {
                    return Err(Error::IllegalArgument(format!(
                        "Missing value for field [{field}]"
                    )));
                };
                let result = modifier.apply(value * f64::from(*factor));
                if result < 0.0 {
                    let (r, v) = (double_to_string(result), double_to_string(value));
                    let mut message = format!(
                        "field value function must not produce negative scores, but got: [{r}] for field value: [{v}]"
                    );
                    match modifier {
                        Modifier::Ln => message.push_str(
                            "; consider using ln1p or ln2p instead of ln to avoid negative scores",
                        ),
                        Modifier::Log => message.push_str(
                            "; consider using log1p or log2p instead of log to avoid negative scores",
                        ),
                        _ => {}
                    }
                    return Err(if scripted {
                        score_error(message)
                    } else {
                        Error::IllegalArgument(message)
                    });
                }
                result
            }
            LeafFunction::RandomDoc {
                doc_base,
                salted_seed,
            } => random(mix(doc_base.wrapping_add(doc), *salted_seed)),
            LeafFunction::RandomId {
                run,
                raw,
                text,
                field_number,
                salted_seed,
            } => random(match field_number {
                Some(number) => {
                    raw.clear();
                    let mut id = IdVisitor {
                        number: *number,
                        value: raw,
                        found: false,
                    };
                    let _ = run.visit(doc, &mut id)?;
                    if id.found {
                        text.clear();
                        decode_uid_into(raw, text);
                        lucene_util::string_helper::murmurhash3_x86_32(text, *salted_seed)
                    } else {
                        *salted_seed
                    }
                }
                None => *salted_seed,
            }),
            LeafFunction::RandomKeyword {
                values,
                salted_seed,
            } => random(if values.advance_exact(doc)? {
                let ord = values.next_ord()?;
                let term = values.lookup_ord(ord)?;
                lucene_util::string_helper::murmurhash3_x86_32(&term, *salted_seed)
            } else {
                *salted_seed
            }),
            LeafFunction::RandomNumeric {
                values,
                numeric,
                salted_seed,
            } => random(if values.advance_exact(doc)? {
                if values.doc_value_count() == 1 && *numeric == Numeric::Long {
                    return Ok(random(hash_long(values.next_value()?, *salted_seed)));
                }
                // `FieldData.toString`: every value as text, sorted as bytes
                // (`SortingBinaryDocValues`) -- the first is the bytewise
                // smallest string, not the smallest number.
                let mut first: Option<String> = None;
                for _ in 0..values.doc_value_count() {
                    let text = numeric.text(values.next_value()?);
                    if first
                        .as_ref()
                        .is_none_or(|f| text.as_bytes() < f.as_bytes())
                    {
                        first = Some(text);
                    }
                }
                let text = first.unwrap_or_default();
                lucene_util::string_helper::murmurhash3_x86_32(text.as_bytes(), *salted_seed)
            } else {
                *salted_seed
            }),
            LeafFunction::Decay {
                values,
                decay,
                numeric,
                origin,
                scale,
                offset,
                mode,
                distances,
            } => {
                let (decay, numeric, origin, scale, offset, mode) =
                    (*decay, *numeric, *origin, *scale, *offset, *mode);
                // `FieldData.replaceMissing(..., 0)`: no value is distance 0.
                let distance = if values.advance_exact(doc)? {
                    distances.clear();
                    for _ in 0..values.doc_value_count() {
                        let v = numeric.decode(values.next_value()?);
                        distances.push(java_max(0.0, (v - origin).abs() - offset));
                    }
                    distances.sort_by(f64::total_cmp);
                    if distances.is_empty() {
                        0.0
                    } else {
                        mode.pick(distances)
                    }
                } else {
                    0.0
                };
                decay.evaluate(distance, scale)
            }
            LeafFunction::GeoDecay {
                values,
                decay,
                origin_lat,
                origin_lon,
                scale,
                offset,
                mode,
                distances,
            } => {
                // `GeoFieldDataScoreFunction`: each point's meters from the
                // origin, less the offset, at least `0`; no value is `0`.
                let distance = if values.advance_exact(doc)? {
                    distances.clear();
                    for _ in 0..values.doc_value_count() {
                        let encoded = values.next_value()?;
                        let lat = GeoEncodingUtils::decode_latitude((encoded >> 32) as i32);
                        let lon = GeoEncodingUtils::decode_longitude(encoded as i32);
                        let meters = lucene_util::sloppy_math::haversin_meters(
                            *origin_lat,
                            *origin_lon,
                            lat,
                            lon,
                        );
                        distances.push(java_max(0.0, meters - *offset));
                    }
                    distances.sort_by(f64::total_cmp);
                    if distances.is_empty() {
                        0.0
                    } else {
                        mode.pick(distances)
                    }
                } else {
                    0.0
                };
                decay.evaluate(distance, *scale)
            }
        })
    }
}

/// HPPC's `BitMixer.mix(key, seed)`: `mix32(key ^ seed)`, MurmurHash3's
/// finalizer.
pub fn mix(key: i32, seed: i32) -> i32 {
    let mut k = (key ^ seed) as u32;
    k = (k ^ (k >> 16)).wrapping_mul(0x85eb_ca6b);
    k = (k ^ (k >> 13)).wrapping_mul(0xc2b2_ae35);
    (k ^ (k >> 16)) as i32
}

/// Hash the decimal representation OpenSearch uses for a singleton
/// integral field. The sign and the magnitude of i64::MIN fit in 20 bytes.
fn hash_long(value: i64, seed: i32) -> i32 {
    let mut bytes = [0u8; 20];
    let mut n = value.unsigned_abs();
    let mut start = bytes.len();
    loop {
        start = start.saturating_sub(1);
        bytes[start] = b'0'.wrapping_add((n % 10) as u8);
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if value < 0 {
        start = start.saturating_sub(1);
        bytes[start] = b'-';
    }
    lucene_util::string_helper::murmurhash3_x86_32(&bytes[start..], seed)
}

/// `(hash & 0x00FFFFFF) / (float) (1 << 24)`: a float in `[0, 1)`.
pub fn random(hash: i32) -> f64 {
    f64::from((hash & 0x00FF_FFFF) as f32 / (1u32 << 24) as f32)
}

pub struct FunctionScoreValues<'c> {
    weights_by_doc: Option<WeightSums>,
    pub scripted: bool,
    pub needs_sub: bool,
    pub combine: Combine,
    pub score_mode: ScoreMode,
    pub max_boost: f32,
    /// Each function's `getWeight()`.
    pub weights: Vec<f32>,
    pub scores: Option<BoxDoubleValues<'c>>,
    pub functions: Vec<(Option<BoxDoubleValues<'c>>, LeafFunction<'c>)>,
    pub value: f64,
}

impl FunctionScoreValues<'_> {
    /// `docSets[i].get(doc)`.
    pub fn in_filter(filter: &mut Option<BoxDoubleValues<'_>>, doc: i32) -> Result<bool> {
        match filter {
            Some(f) => f.advance_exact(doc),
            None => Ok(true),
        }
    }

    /// `FunctionFactorScorer.computeScore(doc, subQueryScore)`.
    pub fn compute(&mut self, doc: i32, sub: f32) -> Result<f64> {
        if let Some(t) = &self.weights_by_doc {
            return Ok(t.sums[t.masks[doc as usize] as usize]);
        }
        let scripted = self.scripted;
        let mut factor = 1.0f64;
        match self.score_mode {
            ScoreMode::First => {
                for (filter, f) in &mut self.functions {
                    if Self::in_filter(filter, doc)? {
                        factor = f.score(doc, sub, scripted)?;
                        break;
                    }
                }
            }
            ScoreMode::Max | ScoreMode::Min => {
                let max = self.score_mode == ScoreMode::Max;
                let mut best = if max {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                };
                for (filter, f) in &mut self.functions {
                    if Self::in_filter(filter, doc)? {
                        let s = f.score(doc, sub, scripted)?;
                        best = if max {
                            java_max(s, best)
                        } else {
                            java_min(s, best)
                        };
                    }
                }
                if best
                    != if max {
                        f64::NEG_INFINITY
                    } else {
                        f64::INFINITY
                    }
                {
                    factor = best;
                }
            }
            ScoreMode::Multiply => {
                for (filter, f) in &mut self.functions {
                    if Self::in_filter(filter, doc)? {
                        factor *= f.score(doc, sub, scripted)?;
                    }
                }
            }
            ScoreMode::Avg | ScoreMode::Sum => {
                let (mut total, mut weights) = (0.0f64, 0.0f64);
                for ((filter, f), w) in self.functions.iter_mut().zip(&self.weights) {
                    if Self::in_filter(filter, doc)? {
                        total += f.score(doc, sub, scripted)?;
                        weights += f64::from(*w);
                    }
                }
                if weights != 0.0 {
                    factor = total;
                    if self.score_mode == ScoreMode::Avg {
                        factor /= weights;
                    }
                }
            }
        }
        Ok(factor)
    }
}

impl FunctionScoreValues<'_> {
    /// The function score of `doc`, whose wrapped query scored `sub`.
    fn score_of(&mut self, doc: i32, sub: f32) -> Result<f64> {
        let factor = self.compute(doc, sub)?;
        let score = self
            .combine
            .combine(f64::from(sub), factor, f64::from(self.max_boost));
        if score < 0.0 || score.is_nan() {
            let message = format!(
                "function score query returned an invalid score: {} for doc: {doc}",
                lucene_painless::number::float_to_string(score)
            );
            return Err(if self.scripted {
                opensearch_error(message)
            } else {
                Error::IllegalArgument(message)
            });
        }
        Ok(f64::from(score))
    }
}

impl DoubleValues for FunctionScoreValues<'_> {
    fn advance_exact(&mut self, doc: i32) -> Result<bool> {
        let sub = match (&mut self.scores, self.needs_sub) {
            (Some(s), true) => {
                if s.advance_exact(doc)? {
                    s.double_value()? as f32
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        self.value = self.score_of(doc, sub)?;
        Ok(true)
    }

    fn double_value(&mut self) -> Result<f64> {
        Ok(self.value)
    }

    /// A batch reads the sub-query scores it is handed, not `scores`.
    fn batch_capable(&self) -> bool {
        true
    }

    fn fill_batch(
        &mut self,
        docs: &[i32],
        scores: &[f32],
        out: &mut [f64],
        has: &mut [bool],
    ) -> Result<()> {
        if let (Some(t), Combine::Multiply, true) =
            (&self.weights_by_doc, self.combine, self.needs_sub)
        {
            let mut valid = true;
            for (i, &doc) in docs.iter().enumerate() {
                let factor = t.capped[t.masks[doc as usize] as usize];
                let value = (f64::from(scores[i]) * factor) as f32;
                valid &= value >= 0.;
                out[i] = f64::from(value);
            }
            if valid {
                has[..docs.len()].fill(true);
                if let Some(&last) = out[..docs.len()].last() {
                    self.value = last;
                }
                return Ok(());
            }
            // Replay the scalar check to report the first invalid doc.
        }
        for (i, &doc) in docs.iter().enumerate() {
            let sub = if self.needs_sub { scores[i] } else { 0.0 };
            out[i] = self.score_of(doc, sub)?;
            has[i] = true;
        }
        if let Some(&last) = out[..docs.len()].last() {
            self.value = last;
        }
        Ok(())
    }
}

#[cfg(test)]
mod numeric_tests {
    use super::*;

    #[test]
    fn decimal_hash_matches_field_data() {
        for n in [i64::MIN, -100, -9, 0, 9, 10, 999999, i64::MAX] {
            for seed in [-13, 0, 7] {
                assert_eq!(
                    super::hash_long(n, seed),
                    lucene_util::string_helper::murmurhash3_x86_32(n.to_string().as_bytes(), seed)
                );
            }
        }
    }

    #[test]
    fn half_floats_decode_like_java() {
        // `HalfFloatPoint.halfFloatToSortableShort(1.5f)`: 0x3e00; a negative flips its low bits.
        assert_eq!(Numeric::HalfFloat.decode(0x3e00), 1.5);
        assert_eq!(
            Numeric::HalfFloat.decode(i64::from(0x3e00i16 ^ 0x7fffu16 as i16 | i16::MIN)),
            -1.5
        );
        assert_eq!(Numeric::HalfFloat.decode(0), 0.0);
        // The smallest subnormal, 2^-24.
        assert_eq!(Numeric::HalfFloat.decode(1), 2.0f64.powi(-24));
        assert_eq!(Numeric::HalfFloat.decode(0x7c00), f64::INFINITY);
    }

    #[test]
    fn unsigned_longs_round_to_odd_then_double() {
        assert_eq!(Numeric::UnsignedLong.decode(5), 5.0);
        assert_eq!(
            Numeric::UnsignedLong.decode(-1),
            18_446_744_073_709_551_616.0
        );
        assert_eq!(
            Numeric::UnsignedLong.decode(i64::MIN),
            9_223_372_036_854_775_808.0
        );
    }

    #[test]
    fn float_text_is_the_double_of_the_float() {
        for (v, text) in [
            (89.22f32, "89.22000122070312"),
            (84.22, "84.22000122070312"),
            (3.5, "3.5"),
        ] {
            assert_eq!(Numeric::Float.text(i64::from(v.to_bits() as i32)), text);
        }
    }

    #[test]
    fn nanos_scaled_and_text() {
        assert_eq!(Numeric::Nanos.decode(1_500_000_999), 1500.0);
        assert_eq!(Numeric::Scaled(0.01).decode(250), 2.5);
        assert_eq!(Numeric::Long.text(-7), "-7");
        assert_eq!(Numeric::UnsignedLong.text(-1), "18446744073709551615");
        assert_eq!(Numeric::Nanos.text(2_000_000), "2");
        assert_eq!(Numeric::Double.text(1.5f64.to_bits() as i64), "1.5");
    }
}

/// The `_id` stored field's bytes: the term the index holds for the document.
struct IdVisitor<'v> {
    number: i32,
    value: &'v mut Vec<u8>,
    found: bool,
}

impl lucene_codecs::stored_fields::StoredFieldVisitor for IdVisitor<'_> {
    fn needs_field(
        &mut self,
        number: i32,
    ) -> lucene_codecs::stored_fields::Result<lucene_codecs::stored_fields::VisitStatus> {
        use lucene_codecs::stored_fields::VisitStatus;
        Ok(if number == self.number {
            VisitStatus::Yes
        } else if self.found {
            VisitStatus::Stop
        } else {
            VisitStatus::No
        })
    }

    fn binary_field(
        &mut self,
        _number: i32,
        value: &[u8],
    ) -> lucene_codecs::stored_fields::Result<()> {
        self.value.clear();
        self.value.extend_from_slice(value);
        self.found = true;
        Ok(())
    }
}

/// `Uid.decodeId`, as the bytes `new BytesRef(String)` makes of its text: a leading `0xFF` marks
/// UTF-8 text, `0xFE` digits packed two to a byte (a trailing `0xF` nibble pads), anything else
/// URL-safe unpadded Base64 of the bytes (after a `0xFD` escape byte, which is dropped).
#[cfg(test)]
fn decode_uid(id: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    decode_uid_into(id, &mut out);
    out
}

/// `decode_uid`, appended to `out`.
fn decode_uid_into(id: &[u8], out: &mut Vec<u8>) {
    match id.split_first() {
        None => {}
        Some((0xFF, text)) => out.extend_from_slice(String::from_utf8_lossy(text).as_bytes()),
        Some((0xFE, packed)) => {
            let mut rest = packed.iter();
            while let Some(b) = rest.next() {
                out.push(b'0'.wrapping_add(b >> 4));
                if rest.len() == 0 && b & 15 == 15 {
                    break;
                }
                out.push(b'0'.wrapping_add(b & 15));
            }
        }
        Some((first, tail)) => {
            let raw = if *first == 0xFD { tail } else { id };
            const A: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
            for chunk in raw.chunks(3) {
                let mut n = 0u32;
                for b in chunk {
                    n = n << 8 | u32::from(*b);
                }
                n <<= 8u32.wrapping_mul(3u32.wrapping_sub(chunk.len() as u32));
                for k in 0..=chunk.len() as u32 {
                    out.push(A[(n >> 18u32.wrapping_sub(6u32.wrapping_mul(k)) & 63) as usize]);
                }
            }
        }
    }
}

#[cfg(test)]
mod uid_tests {
    use super::decode_uid;

    #[test]
    fn decodes_the_three_encodings() {
        assert_eq!(decode_uid(&[0xFF, b'a', b'b']), b"ab");
        assert_eq!(decode_uid(&[0xFE, 0x12, 0x3F]), b"123");
        assert_eq!(decode_uid(&[0xFE, 0x12, 0x34]), b"1234");
        assert_eq!(decode_uid(&[0x01, 0x02, 0x03, 0x04]), b"AQIDBA");
        assert_eq!(decode_uid(&[0xFD, 0xFF, 0xFE]), b"__4");
    }
}
