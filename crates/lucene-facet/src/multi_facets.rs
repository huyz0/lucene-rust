//! `MultiFacets`: dims routed to the [`Facets`] that counted them.

use super::facet_result::{FacetResult, FacetValue};
use super::facets_trait::{sub_list_end, validate_top_n, Facets};
use lucene_search::{Error, Result};

/// `MultiFacets`: each dim of `dim_to_facets` answered by its own
/// [`Facets`], every other dim by the default one (or refused when there is
/// none).
///
/// Java takes a `Map`; [`MultiFacets::get_all_dims`] walks it in its
/// iteration order, which here is the order of the entries given.
///
/// Differs: Java's `getAllDims` adds a mapped dim's `null` `getTopChildren`
/// result to its list; a Rust list has no `null`, so that entry is left out.
/// It still takes one of `getTopDims`' places, as there.
pub struct MultiFacets<'f> {
    dim_to_facets: Vec<(String, &'f dyn Facets)>,
    default_facets: Option<&'f dyn Facets>,
}

impl<'f> MultiFacets<'f> {
    /// `new MultiFacets(dimToFacets, defaultFacets)`.
    pub fn new(
        dim_to_facets: Vec<(String, &'f dyn Facets)>,
        default_facets: Option<&'f dyn Facets>,
    ) -> Self {
        MultiFacets {
            dim_to_facets,
            default_facets,
        }
    }

    fn facets_for(&self, dim: &str) -> Result<&'f dyn Facets> {
        if let Some((_, f)) = self.dim_to_facets.iter().find(|(d, _)| d == dim) {
            return Ok(*f);
        }
        self.default_facets
            .ok_or_else(|| Error::IllegalArgument(format!("invalid dim \"{dim}\"")))
    }
}

impl Facets for MultiFacets<'_> {
    fn get_all_children(&self, dim: &str, path: &[&str]) -> Result<Option<FacetResult>> {
        self.facets_for(dim)?.get_all_children(dim, path)
    }

    fn get_top_children(
        &self,
        top_n: i32,
        dim: &str,
        path: &[&str],
    ) -> Result<Option<FacetResult>> {
        validate_top_n(top_n)?;
        self.facets_for(dim)?.get_top_children(top_n, dim, path)
    }

    fn get_specific_value(&self, dim: &str, path: &[&str]) -> Result<FacetValue> {
        self.facets_for(dim)?.get_specific_value(dim, path)
    }

    fn get_all_dims(&self, top_n: i32) -> Result<Vec<FacetResult>> {
        Ok(self.dims(top_n)?.into_iter().flatten().collect())
    }

    fn get_top_dims(&self, top_n_dims: i32, top_n_children: i32) -> Result<Vec<FacetResult>> {
        let dims = self.dims(top_n_children)?;
        let keep = sub_list_end(top_n_dims)?;
        Ok(dims.into_iter().take(keep).flatten().collect())
    }
}

impl MultiFacets<'_> {
    /// `getAllDims(topN)`, with its `null`s.
    fn dims(&self, top_n: i32) -> Result<Vec<Option<FacetResult>>> {
        validate_top_n(top_n)?;
        let mut results = Vec::new();
        for (dim, facets) in &self.dim_to_facets {
            results.push(facets.get_top_children(top_n, dim, &[])?);
        }
        if let Some(default) = self.default_facets {
            for r in default.get_all_dims(top_n)? {
                if !self.dim_to_facets.iter().any(|(d, _)| *d == r.dim) {
                    results.push(Some(r));
                }
            }
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests;
