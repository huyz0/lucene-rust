//! What a kNN query is checked for before any segment is searched.

use super::Target;
use crate::{Error, Result};

/// `VectorUtil.checkFinite(v)`.
pub(crate) fn check_finite(v: &[f32]) -> Result<()> {
    // Without a branch per component, so that the check is vectorized.
    let finite = v.iter().fold(true, |ok, x| ok & x.is_finite());
    if finite {
        return Ok(());
    }
    match v.iter().position(|x| !x.is_finite()) {
        None => Ok(()),
        Some(i) => Err(Error::InvalidKnnQuery(format!(
            "non-finite value at vector[{i}]={}",
            lucene_util::geo::java_float_string(v[i])
        ))),
    }
}

pub(super) fn check_target(target: Target<'_>) -> Result<()> {
    match target {
        Target::Float(t) => check_finite(t),
        Target::Byte(_) => Ok(()),
    }
}

pub(super) fn check_k(k: usize) -> Result<()> {
    if k < 1 {
        return Err(Error::InvalidKnnQuery(format!(
            "k must be at least 1, got: {k}"
        )));
    }
    Ok(())
}
