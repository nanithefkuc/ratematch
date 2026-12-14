//! Deterministic mathematical interleaver families.
//!
//! Each constructor validates its domain geometry and algebraic or block
//! parameters up front and returns a bijective [`Schedule`] with eagerly
//! populated inverse fibres:
//!
//! - [`rectangular`], [`permuted_columns`], and [`subblocks`] for block-column
//!   and contiguous sub-block interleavers parameterized by [`Padding`].
//! - [`triangular`] for upper-triangular row-write / column-read interleaving.
//! - [`bit_reversal`] and [`qpp`] for algebraic power-of-two bit-reversal and
//!   quadratic permutation polynomial interleavers.
//!
//! [`Schedule`]: crate::schedule::Schedule

mod algebraic;
mod block;
mod triangular;

pub use algebraic::{bit_reversal, qpp};
pub use block::{Padding, permuted_columns, rectangular, subblocks};
pub use triangular::triangular;
