# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and releases follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-21

### Changed

- Specialized `Schedule::gather_rows_into` and `Schedule::scatter_rows_into`
  with const-stride row copy helpers for common small strides (`1`, `2`, `4`,
  `8`, `16`, `32`, `64`), added sequential-write inverse-gather paths for
  non-run-compressed bijective `scatter_into` and `scatter_rows_into`, omitted
  trivial unit-fibre offset tables on bijective schedules (answering `fibre`
  and `multiplicity` arithmetically), and skipped redundant run-table scans on
  bijective constructors while deriving coalesced sub-block runs directly
  (#6).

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
- Adaptive internal contiguous unit-stride run compression in `Schedule` with
  monotone gap-fill and scatter paths, separated medium-run copy chunking,
  vectorized sequential inverse-offset setup, and fixed four-element chunked
  scattered scalar gather/scatter loops.
- `ratematch::interleave`: deterministic interleaver constructors (`rectangular`,
  `permuted_columns`, `subblocks`, `triangular`, `bit_reversal`, `qpp`) with
  `Padding` support.
- Root `ratematch::RateMatchError` (`#[non_exhaustive]`) covering fallible
  geometry/layout validation, exact capacity reservation, domain bounds,
  permutation/bijection checks, and shortening/transmission disjointness.
