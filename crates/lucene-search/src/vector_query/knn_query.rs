//! The builders of [`KnnFloatVectorQuery`] and [`KnnByteVectorQuery`], and
//! the [`KnnQuery`] seam the search reads them through.

use super::*;

macro_rules! knn_query_impl {
    ($t:ident, $elem:ty, $encoding:expr, $variant:ident) => {
        impl $t {
            /// Java's constructor, including its `k < 1` rejection
            /// (`IllegalArgumentException`, *"k must be at least 1"*) and that
            /// of a float target with a component that is not finite.
            pub fn new(field: impl Into<String>, target: Vec<$elem>, k: usize) -> Result<Self> {
                check_k(k)?;
                TargetElement::check(&target[..])?;
                Ok(Self {
                    field: field.into(),
                    target,
                    k,
                    ef_search: 0,
                    visited_limit: 0,
                    similarity: None,
                    filtered_search_threshold: 0,
                    ivf_nprobes: 0,
                    exploration_slack: None,
                    search_effort: 1.0,
                    native_ef_search: None,
                })
            }

            /// See [`KnnFloatVectorQuery::native_ef_search`].
            pub fn with_native_ef_search(mut self, ef_search: Option<usize>) -> Self {
                self.native_ef_search = ef_search;
                self
            }

            /// See [`KnnFloatVectorQuery::ivf_nprobes`].
            pub fn with_ivf_nprobes(mut self, nprobes: usize) -> Self {
                self.ivf_nprobes = nprobes;
                self
            }

            /// See [`KnnFloatVectorQuery::search_effort`].
            pub fn with_search_effort(mut self, effort: f32) -> Self {
                self.search_effort = effort;
                self
            }

            /// See [`KnnFloatVectorQuery::ef_search`].
            pub fn with_ef_search(mut self, ef_search: usize) -> Self {
                self.ef_search = ef_search;
                self
            }

            /// See [`KnnFloatVectorQuery::visited_limit`].
            pub fn with_visited_limit(mut self, visited_limit: u64) -> Self {
                self.visited_limit = visited_limit;
                self
            }

            /// See [`KnnFloatVectorQuery::similarity`].
            pub fn with_similarity(mut self, similarity: VectorSimilarityFunction) -> Self {
                self.similarity = Some(similarity);
                self
            }

            /// See [`KnnFloatVectorQuery::filtered_search_threshold`].
            pub fn with_filtered_search_threshold(mut self, threshold: i32) -> Self {
                self.filtered_search_threshold = threshold;
                self
            }

            /// See [`KnnFloatVectorQuery::exploration_slack`]. A `slack`
            /// that is not a non-negative number, or `hits` of `0`, is
            /// rejected.
            pub fn with_exploration_slack(mut self, hits: usize, slack: f32) -> Result<Self> {
                if hits == 0 || !slack.is_finite() || slack < 0.0 {
                    return Err(Error::InvalidKnnQuery(format!(
                        "exploration slack needs hits >= 1 and a finite slack >= 0, got {hits} and {slack}"
                    )));
                }
                self.exploration_slack = Some((hits, slack));
                Ok(self)
            }
        }

        impl KnnQuery for $t {
            const ENCODING: VectorEncoding = $encoding;

            fn k(&self) -> usize {
                self.k
            }
            fn field(&self) -> &str {
                &self.field
            }
            fn target(&self) -> Target<'_> {
                Target::$variant(&self.target)
            }
            fn ef_search(&self) -> usize {
                self.ef_search
            }
            fn visited_limit(&self) -> u64 {
                self.visited_limit
            }
            fn similarity(&self) -> Option<VectorSimilarityFunction> {
                self.similarity
            }
            fn filtered_search_threshold(&self) -> i32 {
                self.filtered_search_threshold
            }
            fn ivf_nprobes(&self) -> usize {
                self.ivf_nprobes
            }
            fn exploration_slack(&self) -> Option<(usize, f32)> {
                self.exploration_slack
            }
            fn search_effort(&self) -> f32 {
                self.search_effort
            }
            fn native_ef_search(&self) -> Option<usize> {
                self.native_ef_search
            }
        }
    };
}

knn_query_impl!(KnnFloatVectorQuery, f32, VectorEncoding::Float32, Float);
knn_query_impl!(KnnByteVectorQuery, u8, VectorEncoding::Byte, Byte);

/// What the two encodings' queries share, so the fan-out, the per-leaf plan
/// and the field preflight are written once (`AbstractKnnVectorQuery` is
/// exactly this seam in Java).
pub(super) trait KnnQuery {
    const ENCODING: VectorEncoding;
    fn k(&self) -> usize;
    fn field(&self) -> &str;
    fn target(&self) -> Target<'_>;
    fn ef_search(&self) -> usize;
    fn visited_limit(&self) -> u64;
    fn similarity(&self) -> Option<VectorSimilarityFunction>;
    fn filtered_search_threshold(&self) -> i32;
    fn ivf_nprobes(&self) -> usize;
    fn exploration_slack(&self) -> Option<(usize, f32)> {
        None
    }
    fn search_effort(&self) -> f32;
    fn native_ef_search(&self) -> Option<usize>;
}
