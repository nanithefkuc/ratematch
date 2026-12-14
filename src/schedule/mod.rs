//! Pure coordinate maps, zero-allocation transfers, and mother-domain
//! shortening annotations.
//!
//! This module defines:
//!
//! - [`Schedule`]: an immutable finite map from transmitted positions
//!   `0..tx_len` to mother-codeword coordinates `0..code_len`, backed by eager
//!   CSR inverse fibres (`fibre(i)` in strictly ascending transmitted order).
//! - Zero-allocation forward (`gather_into`, `gather_rows_into`) and reverse
//!   (`scatter_into`, `scatter_rows_into`, `fold_into`, `accumulate_assign`,
//!   `accumulate_rows_assign`) transfers on [`Schedule`].
//! - [`Shortening`], [`BoundSchedule`], and [`Coordinate`]: a canonical
//!   mother-domain shortening annotation kept separate from pure coordinate
//!   maps and checked for disjointness upon binding.

mod map;
mod shortening;
mod transfer;

pub use map::Schedule;
pub use shortening::{BoundSchedule, Coordinate, Shortening};
