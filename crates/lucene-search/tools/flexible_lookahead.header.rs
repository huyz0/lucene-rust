//! The syntactic lookaheads of
//! `org.apache.lucene.queryparser.flexible.standard.parser.StandardSyntaxParser`
//! (`jj_3_<n>`, `jj_3R_*`) and its `jj_la1` masks, which scan tokens and build
//! nothing. The output of `crates/lucene-search/tools/gen_flexible.sh`: do not
//! edit it by hand.
//!
//! A `LOOKAHEAD(2)` that matches both tokens succeeds by unwinding
//! (`LookaheadSuccess`, here `Err(Stop)`). With a larger lookahead budget
//! the same scan can return `Ok(false)` normally.

#![allow(clippy::needless_return)]

use super::constants::*;
use super::token_manager::TokenManager;
use crate::javacc::{Runtime, Stop};
