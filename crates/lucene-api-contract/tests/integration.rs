//! The public API outside consumers call, named as they name it. A removal,
//! move or signature change here fails this build; such a change follows
//! `docs/public-api.md` (deprecate first, the owner approves the removal).
//!
//! Each consumer has a generated module of every path it names
//! (`scripts/api-contract.py write`) and a hand-written module that pins the
//! signatures and behaviour it depends on.

#![allow(clippy::arithmetic_side_effects)] // Test arithmetic on small counts.

#[path = "serverless.rs"]
mod serverless;
// Generated (`scripts/api-contract.py write`); kept as the generator writes it.
#[rustfmt::skip]
#[path = "serverless_paths.rs"]
mod serverless_paths;
