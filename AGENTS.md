# AGENTS.md — `ratematch`

Crate-local authority for `ratematch` (Layer 1: finite coordinate maps
$\pi : [M] \to [N]$, eager stable inverse CSR fibres, deterministic
interleavers, forward gather, reverse fibre accumulation, and mother-domain
shortening).

## Toolchain, Features & Commands

- MSRV: Rust `1.93`, edition `2024`, `#![no_std]` + `alloc`, `#![forbid(unsafe_code)]`.
- Dependencies: zero runtime dependencies (`[dependencies]` is empty);
  dev-only `criterion = "=0.8.2"` on non-wasm targets.
- Features: `default = []` (no optional Cargo features).
- Validation: `just validate` runs `lint`, `doc`, `features`, `examples`, and
  `coverage` (`>= 95%` lines). Standalone checks: `just validate cross`,
  `just validate api`, `just validate package`, `just validate publish-dry`.
  Regenerate `api/surface.txt` only for authorized API changes via `just api-update`.

## Closed Public Module Set (`A1`)

Every stable item has one canonical path; do not add duplicate root re-exports.

| Path | Owned Surface |
| --- | --- |
| `ratematch` (root) | `RateMatchError` |
| `ratematch::schedule` | `Schedule`, `Shortening`, `BoundSchedule<'a>`, `Coordinate` |
| `ratematch::interleave` | `Padding`, `rectangular`, `permuted_columns`, `subblocks`, `triangular`, `bit_reversal`, `qpp` |

## Error Classification (`A3`)

| Category | Mechanism | Operations |
| --- | --- | --- |
| Type-constant invariants (`E1`) | Trait bounds, lifetimes & private fields | `T: Copy` on direct gather/scatter; `FnMut` bounds on fold/accumulate; borrowed `'a` on `BoundSchedule<'a>`; private validated `Schedule`/`Shortening` internals |
| Caller contract violations (`E3`) | Panic (`#[track_caller]`) | Mismatched mother (`N`) or transmitted (`M`) slice lengths, invalid fixed-stride row geometry (zero stride, `len * stride` overflow, buffer/fill length mismatch), non-injective `scatter_into` / `scatter_rows_into`, or out-of-range coordinate/fibre indices in `Schedule` / `Shortening` / `BoundSchedule<'a>` queries |
| Construction, composition & binding (`E4`) | `Result<_, RateMatchError>` | See variant table below (`#[non_exhaustive]`) |

Every `RateMatchError` variant must be constructed by library code:

| Variant | Construction Condition |
| --- | --- |
| `GeometryOverflow { count, factor }` | `count` exceeds `u32::MAX` or `count * factor` overflows `usize` / `isize::MAX` layout limits |
| `ReserveFailed { bytes }` | Global allocator rejected exact `try_reserve_exact` capacity reservation |
| `IndexOutOfRange { position, index, bound }` | Input coordinate `index` at `position` is `>= bound` |
| `DuplicateIndex { index }` | Set-valued or injective coordinate selection contains repeated `index` |
| `NotPermutation { index }` | Input or generated mapping repeats image `index` instead of forming a permutation |
| `ZeroColumns` | Block or column interleaver received zero columns or an empty ordering slice |
| `UnevenSubblocks { len, blocks }` | Contiguous sub-block interleaver `len` is not divisible by `blocks` |
| `InvalidStart { start, len }` | Circular buffer physical `start` offset is out of range for mother length `len` |
| `NoEligibleCoordinate` | Non-empty circular selection has zero eligible (non-skipped) coordinates |
| `InvalidWindow { start, end, len }` | Transmitted window `start..end` is reversed (`start > end`) or exceeds `len` |
| `NotPowerOfTwo { len }` | Bit-reversal interleaver length `len` is zero or not a power of two |
| `LengthMismatch { expected, got }` | Domain lengths required to match in composition or binding differed |
| `NotBijective` | Inversion requested on a `Schedule` that is not a bijection |
| `ShortenedTransmitted { index }` | Mother coordinate `index` marked in `Shortening` also appears in `Schedule` image when binding `BoundSchedule<'a>` |

## Crate-Local Invariants

- **Direction convention:** `a.then(&b)` means `c(k) = a(b(k))` (generator
  matrix product $G_c = G_b G_a$).
- **Canonical ordered fold:** Fresh folds initialize `0..N` ascending, then all
  reverse updates visit transmitted indices `0..M` ascending (never reassociate
  silently via CSR fibre order).
- **Two-layer shortening:** `Shortening` lives independently in `[N]`;
  `BoundSchedule<'a>` proves $S \cap \operatorname{im}(\pi) = \emptyset$;
  `Schedule` never infers shortening from empty fibres.
- **Fallible construction & zero-alloc execution (`A4`):** All construction
  allocation is fallible (`try_reserve_exact` + checked layouts; no `vec!`,
  `.clone()`, or `to_vec()` in `src/`); execution transfers allocate zero bytes,
  proven by `tests/zero_alloc.rs`.
- **Code layout:** `src/lib.rs` and every `mod.rs` contain declarations, docs,
  and canonical re-exports only.
