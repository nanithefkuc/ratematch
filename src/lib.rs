//! Coordinate maps: code-to-transmitted-block index schedules, interleavers,
//! forward gather, and reverse fibre accumulation.
//!
//! `ratematch` owns finite coordinate maps $\pi : \[M\] \to \[N\]$ with ordered
//! inverse fibres and an independent mother-domain shortening annotation:
//!
//! - [`schedule`]: pure coordinate [`schedule::Schedule`] values, eager CSR
//!   inverse fibres, zero-allocation scalar and fixed-stride row transfers,
//!   and validated mother-domain [`schedule::Shortening`] bindings.
//! - [`interleave`]: deterministic mathematical interleaver families
//!   ([`interleave::rectangular`], [`interleave::permuted_columns`],
//!   [`interleave::subblocks`], [`interleave::triangular`],
//!   [`interleave::bit_reversal`], and [`interleave::qpp`]).

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;

mod error;
pub mod interleave;
pub(crate) mod layout;
pub mod schedule;

pub use error::RateMatchError;
