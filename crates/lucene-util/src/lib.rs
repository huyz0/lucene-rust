//! lucene-util: low-level primitives shared across the port.

// Unit tests call `unsafe` entry points with pointers they own; the contract
// is stated once on each function, not repeated at every call.
#![cfg_attr(test, allow(clippy::undocumented_unsafe_blocks))]

pub mod automaton;
pub mod base36;
pub mod bit_util;
pub mod bits;
pub mod bytes_ref_hash;
pub mod cpu;
pub mod doc_id_sort;
pub mod fixed_bit_set;
pub mod float_heap;
pub mod fx_hash;
pub mod gemm;
pub mod geo;
pub mod group_top;
pub mod half_float;
pub mod heads;
pub mod hit_compact;
pub mod inflate;
pub mod java_random;
pub mod live_docs;
pub mod lz4_fast;
pub mod math_util;
pub mod max_sim;
pub mod memory;
#[cfg(target_arch = "aarch64")]
mod neon;
pub mod numeric_utils;
pub mod packed;
pub mod packed_longs;
pub mod point_values_relation;
pub(crate) mod popcount;
pub mod quantization;
pub mod s2;
pub mod shared_text;
pub mod simd;
pub mod sloppy_math;
pub mod small_float;
pub mod sorter;
pub mod sparse_fixed_bit_set;
pub mod splittable_random;
pub mod strict_math;
pub mod string_helper;
pub mod term_interner;
pub mod ternary_long_heap;
pub mod vector_util;
pub mod version;
pub mod vint;
// Shared test scratch directories (see the module docs). Compiled only for this
// crate's own tests and for consumers that opt in via the `test-support`
// feature on a `[dev-dependencies]` edge -- never in a production build.
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod zigzag;

pub use fixed_bit_set::FixedBitSet;
pub use splittable_random::SplittableRandom;
pub use term_interner::{TermId, TermInterner};
pub use ternary_long_heap::TernaryLongHeap;
