# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and releases follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- Added adaptive internal contiguous unit-stride run compression in `Schedule`,
  accelerating block-contiguous gathers, injective fill-and-scatter transfers,
  row transfers, and canonical ordered folds and accumulations without changing
  the public API or adding descriptor overhead to scattered maps.
- Vectorized sequential inverse-offset initialization in bijection constructors,
  separated medium-run copy chunking from scalar gather loops, and processed
  scattered scalar gathers and scatters in fixed four-element chunks.

## [0.1.0] - 2026-12-14

### Added

- Initial `ratematch` Layer-1 crate owning finite coordinate maps
  $\pi : [M] \to [N]$, deterministic interleavers, forward gather, and reverse
  fibre accumulation (`#![no_std]` with `alloc`, `#![forbid(unsafe_code)]`,
  zero runtime dependencies, MSRV `1.93`, edition `2024`).
- `ratematch::schedule`: pure coordinate `Schedule` with eager stable inverse
  CSR fibres, zero-allocation scalar and fixed-stride row transfers, canonical
  ordered folds, composition, bijection inversion, windowing, and independent
  mother-domain `Shortening` + validated `BoundSchedule<'a>` bindings
  (`Coordinate`).
- `ratematch::interleave`: deterministic interleaver constructors (`rectangular`,
  `permuted_columns`, `subblocks`, `triangular`, `bit_reversal`, `qpp`) with
  `Padding` support.
- Root `ratematch::RateMatchError` (`#[non_exhaustive]`) covering fallible
  geometry/layout validation, exact capacity reservation, domain bounds,
  permutation/bijection checks, and shortening/transmission disjointness.
