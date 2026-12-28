//! What a kNN query is checked for before any segment is searched.

use super::Target;
use crate::{Error, Result};

/// `VectorUtil.checkFinite` of a query's target.
pub(crate) fn check_finite(target: &[f32]) -> Result<()> {
    match target.iter().enumerate().find(|(_, v)| !v.is_finite()) {
        None => Ok(()),
        Some((i, v)) => Err(Error::InvalidKnnQuery(format!(
            "non-finite value at vector[{i}]={v}"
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
