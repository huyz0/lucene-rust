//! Faiss index factory strings and index parameters, for the index types
//! this port builds and searches.
//!
//! Lucene's `FaissKnnVectorsFormat` takes a factory string (`description`,
//! default `IDMap,HNSW16`) and a parameter string (`indexParams`, default
//! `efConstruction=100`). Supported here:
//!
//! * HNSW and IVF with `PQ<m>x<bits>` (default 8 bits)
//! * `[IDMap,]Flat` and `[IDMap,]SQ8`
//! * `[IDMap,]HNSW<M>[,Flat]` and `[IDMap,]HNSW<M>,SQ8`
//! * `[IDMap,]IVF<nlist>,Flat` and `[IDMap,]IVF<nlist>,SQ8`
//!
//! Any other string is a clear [`Error::Description`], never a silent
//! substitute: the other scalar quantizers (`SQ4`, `SQfp16`, ...),
//! `RFlat` refinement, PCA and the rest of Faiss's factory language are not
//! built.

use crate::error::{Error, Result};

/// The shape a factory string names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `Flat`: exhaustive search.
    Flat,
    /// `HNSW<M>[,Flat]`: a graph of `m` links per vertex (`2 * m` at level 0).
    Hnsw {
        /// Links per vertex.
        m: usize,
    },
    /// `IVF<nlist>,Flat`: `nlist` inverted lists over flat codes.
    Ivf {
        /// Number of lists.
        nlist: usize,
    },
}

/// A parsed factory string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Description {
    /// Whether the index is wrapped in `IndexIDMap` (`IDMap,` prefix).
    pub id_map: bool,
    /// The index named.
    pub kind: Kind,
    /// Whether vectors are stored as `SQ8` codes instead of floats.
    pub sq8: bool,
    /// Product quantizer (subvectors, bits per subvector).
    pub pq: Option<(usize, usize)>,
}

const SUPPORTED: &str =
    "[IDMap,]Flat|SQ8, [IDMap,]HNSW<M>[,Flat|SQ8|PQ<m>x<bits>] or [IDMap,]IVF<nlist>,Flat|SQ8|PQ<m>x<bits>";

fn refuse<T>(description: &str, reason: impl Into<String>) -> Result<T> {
    Err(Error::Description {
        description: description.to_string(),
        reason: reason.into(),
    })
}

fn number(description: &str, token: &str, prefix: &str) -> Result<usize> {
    match token[prefix.len()..].parse::<usize>() {
        Ok(n) if n > 0 => Ok(n),
        _ => refuse(
            description,
            format!("[{token}] needs a positive number after {prefix}"),
        ),
    }
}

/// Parses a factory string.
///
/// # Errors
/// [`Error::Description`] for any string outside the supported forms.
pub fn parse_description(description: &str) -> Result<Description> {
    let tokens: Vec<&str> = description.split(',').map(str::trim).collect();
    let (id_map, rest) = match tokens.split_first() {
        Some((&"IDMap", rest)) => (true, rest),
        _ => (false, tokens.as_slice()),
    };
    let mut pq = None;
    let flat;
    let rest = match rest {
        [kind, code]
            if (kind.starts_with("IVF") || kind.starts_with("HNSW")) && code.starts_with("PQ") =>
        {
            let (groups, width) = code.split_once('x').unwrap_or((code, "8"));
            let bits = number(description, width, "")?;
            let m = number(description, groups, "PQ")?;
            if bits > 8 || m > 1024 {
                return refuse(description, "PQ supports up to 1024 groups and 8 bits");
            }
            pq = Some((m, bits));
            flat = [*kind, "Flat"];
            &flat[..]
        }
        _ => rest,
    };
    let (kind, sq8) = match rest {
        ["Flat"] => (Kind::Flat, false),
        ["SQ8"] => (Kind::Flat, true),
        [h] | [h, "Flat"] if h.starts_with("HNSW") => (
            Kind::Hnsw {
                m: number(description, h, "HNSW")?,
            },
            false,
        ),
        [h, "SQ8"] if h.starts_with("HNSW") => (
            Kind::Hnsw {
                m: number(description, h, "HNSW")?,
            },
            true,
        ),
        [i, storage @ ("Flat" | "SQ8")] if i.starts_with("IVF") => (
            Kind::Ivf {
                nlist: number(description, i, "IVF")?,
            },
            *storage == "SQ8",
        ),
        [] | [""] => return refuse(description, format!("it is empty; supported: {SUPPORTED}")),
        other => {
            return refuse(
                description,
                format!("[{}] is not built; supported: {SUPPORTED}", other.join(",")),
            )
        }
    };
    if matches!(kind, Kind::Hnsw { m: 1 }) {
        return refuse(description, "HNSW needs at least two links per vertex");
    }
    Ok(Description {
        id_map,
        kind,
        sq8,
        pq,
    })
}

/// The index parameters this port applies (`ParameterSpace::set_index_parameters`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IndexParams {
    /// `efConstruction`.
    pub ef_construction: Option<usize>,
    /// `efSearch`.
    pub ef_search: Option<usize>,
    /// `nprobe`.
    pub nprobe: Option<usize>,
}

/// Parses `key=value,key=value` index parameters.
///
/// # Errors
/// [`Error::Invalid`] for a malformed pair or a parameter this port does not
/// apply.
pub fn parse_params(params: &str) -> Result<IndexParams> {
    let mut out = IndexParams::default();
    for pair in params.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let Some((key, value)) = pair.split_once('=') else {
            return Err(Error::Invalid(format!(
                "index parameter [{pair}] is not key=value"
            )));
        };
        let Ok(n) = value.trim().parse::<usize>() else {
            return Err(Error::Invalid(format!(
                "index parameter [{pair}] needs a whole number"
            )));
        };
        match key.trim() {
            "efConstruction" => out.ef_construction = Some(n),
            "efSearch" => out.ef_search = Some(n),
            "nprobe" => out.nprobe = Some(n),
            other => {
                return Err(Error::Invalid(format!(
                    "index parameter [{other}] is not supported"
                )))
            }
        }
    }
    Ok(out)
}
