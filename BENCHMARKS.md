# Benchmarks

## How to Read These Results

- Host order: `Golden Cove / Willow Cove`. Each cell reports independent per-host medians across three runs (`pub-1`..`pub-3`), not paired ratios.
- Direction: higher `Melem/s` is better; lower `ns/op` and `µs/op` are better.
- Element accounting: `Melem/s` (`10^6` elements/s) divides the block length (`n`), transmitted length (`tx_len`), or `code_len * stride` by the median wall-clock duration.
- Precision: three significant figures. Competitor tables report the median of three independent Criterion baseline medians (`pub-1`..`pub-3`); the `benches/schedules.rs` paired table reports same-session interleaved ABBAAB 3-round medians (`base` = `0.1.0`, `cand` = unreleased `#6`).

## Hosts & Provenance

| Host | CPU | OS | Rust | C++ Compiler | Pinned Core |
| --- | --- | --- | --- | --- | --- |
| Golden Cove | 12th Gen Intel Core i7-12700K | Linux 7.2.6-1-cachyos | 1.100.1 (20ddd0171 2026-11-25) | GCC 16.2.1 | CPU 8 (isolated) |
| Willow Cove | 11th Gen Intel Core i5-1135G7 | Linux 7.2.7-arch1-1 | 1.100.1 (20ddd0171 2026-11-25) | GCC 16.2.1 | CPU 3 (isolated) |

| Setting | Value |
| --- | --- |
| Crate | `ratematch` `0.1.0` (zero runtime dependencies; `default = []`) |
| Harness | Public-API suite `benches/schedules.rs` and standalone unpublished package `benches/compare/`, Criterion `0.8.2` |
| Build profile | `bench` (`lto = "thin"`, `codegen-units = 1`; AFF3CT C++17 built with `-O3`) |
| Execution | Single-threaded (`RAYON_NUM_THREADS=1`), exclusive host benchmark lock, isolated core pin, ASLR disabled (`setarch -R`) |
| Sampling | `benches/compare`: 20 samples/case/run, 500 ms warm-up, 1500 ms measurement window, 3 runs (`pub-1`..`pub-3`); `benches/schedules.rs` paired `#6` run: 20 samples/case/round, 200 ms warm-up, 500 ms measurement window, 3 interleaved rounds/arm (ABBAAB) |
| Correctness gate | `verify_all()` confirms bit-exact LUT, scalar gather/scatter, LDPC puncture/depuncture, circular select/fold, and row-gather equivalence before timing |

### Permissive Competitors

| Library | Version / Pin | License | Entry Points Measured |
| --- | --- | --- | --- |
| `aff3ct` | `v4.8.0` (`0b10f5cc8931c4b8deacdeade303a6bc522260bf`, `MIPP` `9582f844b2b111829d3aa52f97ebd1efcec66ac7`) | MIT | `Interleaver_core_LTE`, `Interleaver_core_row_column`, `module::Interleaver::{interleave, deinterleave, interleave_reordering}`, `module::Puncturer_LDPC::{puncture, depuncture}` |
| `comnum-fec` | `0.3.1` | MIT OR Apache-2.0 | `interleaving::Interleaver::{qpp, block, interleave, deinterleave}`, `puncture::BitSelection::{select, accumulate_into}` |
| `pccc` | `0.4.0` | MIT | `Interleaver::{new, interleave, deinterleave}` |

## Competitor Comparisons

### Schedule & Permutation Construction

| Operation | Elements (`n`) | `ratematch` (`ns/op`) | `aff3ct` (`ns/op`) | `comnum-fec` (`ns/op`) | `pccc` (`ns/op`) | `ratematch` (`Melem/s`) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| QPP (`qpp`) | 256 | 345 / 636 | 12500 / 21100 | 1420 / 2290 | — | 743 / 403 |
| QPP (`qpp`) | 1024 | 1330 / 2380 | 16600 / 32000 | 5610 / 8980 | — | 771 / 430 |
| QPP (`qpp`) | 4096 | 5020 / 9010 | 42700 / 87100 | 22300 / 35700 | — | 816 / 454 |
| Rectangular (`32` cols) | 256 | 219 / 429 | 191 / 359 | 332 / 534 | — | 1170 / 597 |
| Rectangular (`32` cols) | 1024 | 910 / 1420 | 753 / 1570 | 1310 / 2070 | — | 1130 / 720 |
| Rectangular (`32` cols) | 4096 | 3220 / 5680 | 2800 / 5080 | 5240 / 8220 | — | 1270 / 721 |
| From permutation (`permutation`) | 256 | 150 / 292 | — | — | 2980 / 6170 | 1710 / 878 |
| From permutation (`permutation`) | 1024 | 495 / 995 | — | — | 12900 / 23700 | 2070 / 1030 |
| From permutation (`permutation`) | 4096 | 1990 / 3860 | — | — | 70000 / 128000 | 2060 / 1060 |

### Forward Scalar Gather

| Operation | Elements (`n`) | `ratematch` (`ns/op`) | `aff3ct` (`ns/op`) | `comnum-fec` (`ns/op`) | `pccc` (`ns/op`) | `ratematch` (`Melem/s`) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| QPP (`f32`) | 256 | 45.1 / 114 | 66.5 / 144 | 68.7 / 137 | 120 / 230 | 5680 / 2240 |
| QPP (`f32`) | 1024 | 173 / 420 | 230 / 519 | 240 / 518 | 448 / 887 | 5920 / 2440 |
| QPP (`f32`) | 4096 | 693 / 1690 | 891 / 2790 | 912 / 2050 | 2220 / 4220 | 5910 / 2430 |
| Circular select (`3n/4`, `f32`) | 256 | 8.31 / 19.7 | — | 55.7 / 109 | — | 23100 / 9730 |
| Circular select (`3n/4`, `f32`) | 1024 | 18.6 / 47.5 | — | 185 / 419 | — | 41200 / 16200 |
| Circular select (`3n/4`, `f32`) | 4096 | 49.9 / 88.6 | — | 684 / 1500 | — | 61500 / 34700 |
| LDPC puncture (`3n/4`, `i32`) | 256 | 9.88 / 20.4 | 26.9 / 50.4 | — | — | 19400 / 9390 |
| LDPC puncture (`3n/4`, `i32`) | 1024 | 22.4 / 48.6 | 33.7 / 72.4 | — | — | 34400 / 15800 |
| LDPC puncture (`3n/4`, `i32`) | 4096 | 81.5 / 182 | 86.2 / 204 | — | — | 37700 / 16900 |

Note: `comnum-fec` allocates a new output `Vec` on each `interleave`/`select`/`deinterleave` call, whereas `ratematch`, `aff3ct`, and `pccc` write into caller-provided buffers. For schedules dominated by contiguous unit-stride runs (such as block-aligned LDPC puncturing, circular selection, shortening, and identity), `ratematch` coalesces runs internally and transfers contiguous spans via slice copies, while using fixed four-element chunked element indexing for scattered maps.

### Reverse Scalar Scatter & Fold

| Operation | Elements (`n`) | `ratematch` (`ns/op`) | `aff3ct` (`ns/op`) | `comnum-fec` (`ns/op`) | `pccc` (`ns/op`) | `ratematch` (`Melem/s`) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| QPP deinterleave (`f32`) | 256 | 56.9 / 116 | 66.7 / 144 | 100 / 167 | 120 / 234 | 4500 / 2220 |
| QPP deinterleave (`f32`) | 1024 | 221 / 439 | 230 / 702 | 366 / 656 | 447 / 886 | 4640 / 2330 |
| QPP deinterleave (`f32`) | 4096 | 956 / 1740 | 892 / 2810 | 1660 / 2610 | 2200 / 4280 | 4280 / 2350 |
| Circular fold (`2n -> n`, `f64`) | 256 | 62.0 / 133 | — | 153 / 307 | — | 8260 / 3860 |
| Circular fold (`2n -> n`, `f64`) | 1024 | 254 / 427 | — | 590 / 1210 | — | 8050 / 4800 |
| Circular fold (`2n -> n`, `f64`) | 4096 | 1280 / 2740 | — | 3310 / 6890 | — | 6390 / 2990 |
| LDPC depuncture (`3n/4 -> n`, `f32`) | 256 | 14.9 / 26.9 | 32.4 / 61.1 | — | — | 17100 / 9520 |
| LDPC depuncture (`3n/4 -> n`, `f32`) | 1024 | 30.5 / 52.5 | 52.3 / 84.6 | — | — | 33600 / 19500 |
| LDPC depuncture (`3n/4 -> n`, `f32`) | 4096 | 104 / 208 | 105 / 211 | — | — | 39300 / 19700 |

### Fixed-Stride Row Gather (`code_len = 1024`, `f32`)

| Stride (`q`) | `ratematch` (`ns/op`) | `aff3ct` (`ns/op`) | `ratematch` (`Melem/s`) | `aff3ct` (`Melem/s`) |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 1870 / 2930 | 411 / 921 | 2190 / 1400 | 9970 / 4450 |
| 16 | 2200 / 5550 | 2710 / 7840 | 7450 / 2950 | 6040 / 2090 |
| 64 | 5660 / 11100 | 6910 / 11900 | 11600 / 5920 | 9480 / 5520 |

## `ratematch` Public-API Baselines (No Direct Permissive Competitor)

No standalone permissive competitor implementation with equivalent semantics was found for:
- general circular buffer construction with arbitrary start offset and physical skip set (`Schedule::circular`),
- leading/trailing-padded `permuted_columns`, divisible `subblocks`, `triangular`, or `bit_reversal` schedule construction,
- pure coordinate-map composition (`Schedule::then`) and CSR fibre scanning (`Schedule::fibre`),
- multi-round HARQ accumulation (`Schedule::accumulate_assign`), and
- generic injective fixed-stride row scatter/accumulation (`Schedule::scatter_rows_into`, `Schedule::accumulate_rows_assign`).

### Schedule Construction & Composition (`benches/schedules.rs`, Paired `0.1.0` → `#6`)

| Operation | Elements (`n`) | Base (`ns/op`) | Candidate (`ns/op`) | Delta (`%`) |
| --- | ---: | ---: | ---: | ---: |
| `Schedule::from_indices` | 256 | 511 / 862 | 508 / 880 | -0.60 / +2.08 |
| `Schedule::from_indices` | 1024 | 1910 / 3220 | 1870 / 3270 | -1.79 / +1.58 |
| `Schedule::from_indices` | 4096 | 7710 / 12900 | 7560 / 13500 | -1.88 / +4.82 |
| `Schedule::keep` (`3n/4`) | 256 | 645 / 1080 | 645 / 1110 | +0.08 / +2.43 |
| `Schedule::keep` (`3n/4`) | 1024 | 2460 / 4010 | 2440 / 4060 | -0.95 / +1.03 |
| `Schedule::keep` (`3n/4`) | 4096 | 9650 / 15600 | 9500 / 16000 | -1.60 / +2.06 |
| `Schedule::circular` (`3n/2`) | 256 | 1050 / 1820 | 1050 / 1890 | +0.07 / +4.30 |
| `Schedule::circular` (`3n/2`) | 1024 | 4010 / 6730 | 3710 / 6970 | -7.53 / +3.60 |
| `Schedule::circular` (`3n/2`) | 4096 | 15000 / 29000 | 14700 / 28700 | -1.90 / -1.12 |
| `interleave::rectangular` (`32` cols) | 256 | 218 / 417 | 197 / 313 | -9.63 / -24.9 |
| `interleave::rectangular` (`32` cols) | 1024 | 817 / 1420 | 736 / 1190 | -9.96 / -16.3 |
| `interleave::rectangular` (`32` cols) | 4096 | 3260 / 5650 | 2930 / 4910 | -10.3 / -13.1 |
| `interleave::permuted_columns` (`32` cols) | 256 | 263 / 476 | 251 / 470 | -4.34 / -1.30 |
| `interleave::permuted_columns` (`32` cols) | 1024 | 876 / 1450 | 801 / 1370 | -8.56 / -5.62 |
| `interleave::permuted_columns` (`32` cols) | 4096 | 3360 / 5840 | 3010 / 5100 | -10.3 / -12.6 |
| `interleave::triangular` | 256 | 225 / 464 | 212 / 433 | -5.84 / -6.68 |
| `interleave::triangular` | 1024 | 840 / 1650 | 784 / 1620 | -6.71 / -1.34 |
| `interleave::triangular` | 4096 | 3270 / 6040 | 2810 / 5760 | -14.1 / -4.56 |
| `interleave::bit_reversal` | 256 | 329 / 786 | 304 / 727 | -7.59 / -7.54 |
| `interleave::bit_reversal` | 1024 | 1280 / 3060 | 1190 / 2890 | -7.38 / -5.55 |
| `interleave::bit_reversal` | 4096 | 4770 / 11400 | 4520 / 10800 | -5.29 / -5.24 |
| `interleave::qpp` | 256 | 345 / 633 | 324 / 580 | -6.12 / -8.39 |
| `interleave::qpp` | 1024 | 1340 / 2380 | 1250 / 2220 | -6.34 / -6.77 |
| `interleave::qpp` | 4096 | 5050 / 9050 | 4760 / 8470 | -5.60 / -6.40 |
| `Schedule::then` (`qpp -> circular`) | 256 | 460 / 822 | 477 / 856 | +3.52 / +4.04 |
| `Schedule::then` (`qpp -> circular`) | 1024 | 1910 / 3210 | 1790 / 3300 | -6.45 / +2.90 |
| `Schedule::then` (`qpp -> circular`) | 4096 | 7430 / 12800 | 7610 / 13500 | +2.37 / +5.21 |
| `Schedule::then` (`permuted_cols -> repeat`) | 256 | 1000 / 1820 | 953 / 1870 | -4.90 / +2.96 |
| `Schedule::then` (`permuted_cols -> repeat`) | 1024 | 3700 / 6530 | 3340 / 6900 | -9.57 / +5.74 |
| `Schedule::then` (`permuted_cols -> repeat`) | 4096 | 19200 / 33900 | 19600 / 35100 | +2.41 / +3.54 |

### Prepared Transfers & Fibre Scans (`benches/schedules.rs`, Paired `0.1.0` → `#6`)

| Operation | Shape | Base (`ns/op`) | Candidate (`ns/op`) | Delta (`%`) |
| --- | ---: | ---: | ---: | ---: |
| `gather_into` (`identity`, `f32`) | 256 | 9.56 / 19.1 | 9.52 / 21.9 | -0.39 / +14.8 |
| `gather_into` (`identity`, `f32`) | 1024 | 27.0 / 56.8 | 27.2 / 55.9 | +0.42 / -1.63 |
| `gather_into` (`identity`, `f32`) | 4096 | 94.7 / 308 | 94.7 / 308 | +0.01 / -0.14 |
| `gather_into` (`qpp`, `f32`) | 256 | 43.5 / 113 | 43.1 / 113 | -0.81 / -0.21 |
| `gather_into` (`qpp`, `f32`) | 1024 | 185 / 420 | 173 / 419 | -6.49 / -0.12 |
| `gather_into` (`qpp`, `f32`) | 4096 | 778 / 1690 | 730 / 1700 | -6.20 / +0.46 |
| `gather_into` (`circular_puncture`, `3n/4`) | 256 | 6.86 / 15.8 | 7.37 / 15.4 | +7.52 / -2.44 |
| `gather_into` (`circular_puncture`, `3n/4`) | 1024 | 21.0 / 45.8 | 21.0 / 44.8 | -0.07 / -2.09 |
| `gather_into` (`circular_puncture`, `3n/4`) | 4096 | 72.6 / 98.2 | 72.6 / 98.6 | -0.06 / +0.35 |
| `gather_into` (`circular_repeat`, `2n`) | 256 | 15.9 / 36.8 | 16.1 / 37.2 | +1.15 / +1.06 |
| `gather_into` (`circular_repeat`, `2n`) | 1024 | 39.8 / 113 | 40.8 / 110 | +2.73 / -2.99 |
| `gather_into` (`circular_repeat`, `2n`) | 4096 | 142 / 262 | 188 / 281 | +32.3 / +7.11 |
| `scatter_into` (`bijection_qpp`, `f32`) | 256 | 56.8 / 120 | 46.8 / 115 | -17.5 / -4.68 |
| `scatter_into` (`bijection_qpp`, `f32`) | 1024 | 222 / 438 | 183 / 423 | -17.7 / -3.38 |
| `scatter_into` (`bijection_qpp`, `f32`) | 4096 | 1050 / 1780 | 784 / 1710 | -25.4 / -3.93 |
| `scatter_into` (`injective_circular`, `3n/4`) | 256 | 9.01 / 19.5 | 9.36 / 22.7 | +3.86 / +16.6 |
| `scatter_into` (`injective_circular`, `3n/4`) | 1024 | 20.9 / 43.0 | 24.6 / 46.8 | +17.4 / +8.88 |
| `scatter_into` (`injective_circular`, `3n/4`) | 4096 | 84.1 / 118 | 87.3 / 128 | +3.87 / +8.64 |
| `fold_into` (`repeated_circular`, `2n`, `f32`) | 256 | 34.7 / 75.4 | 33.1 / 81.2 | -4.58 / +7.70 |
| `fold_into` (`repeated_circular`, `2n`, `f32`) | 1024 | 134 / 237 | 138 / 236 | +2.66 / -0.29 |
| `fold_into` (`repeated_circular`, `2n`, `f32`) | 4096 | 474 / 1060 | 516 / 958 | +8.83 / -9.60 |
| `accumulate_assign` (`harq_3rounds`, `3n/2`, `f32`) | 256 | 35.8 / 72.3 | 35.4 / 73.9 | -1.04 / +2.15 |
| `accumulate_assign` (`harq_3rounds`, `3n/2`, `f32`) | 1024 | 116 / 241 | 115 / 243 | -0.82 / +0.99 |
| `accumulate_assign` (`harq_3rounds`, `3n/2`, `f32`) | 4096 | 522 / 1010 | 510 / 997 | -2.23 / -1.20 |
| `gather_rows_into` (`qpp`, `n=1024`) | `s=4` | 2100 / 3100 | 416 / 772 | -80.2 / -75.1 |
| `gather_rows_into` (`qpp`, `n=1024`) | `s=16` | 2020 / 5470 | 2480 / 5550 | +22.8 / +1.34 |
| `gather_rows_into` (`qpp`, `n=1024`) | `s=64` | 5640 / 11100 | 7010 / 13500 | +24.3 / +21.8 |
| `scatter_rows_into` (`bijection_qpp`, `n=1024`) | `s=4` | 2000 / 3110 | 449 / 778 | -77.6 / -75.0 |
| `scatter_rows_into` (`bijection_qpp`, `n=1024`) | `s=16` | 3170 / 6960 | 1160 / 5960 | -63.3 / -14.4 |
| `scatter_rows_into` (`bijection_qpp`, `n=1024`) | `s=64` | 7820 / 14600 | 6840 / 13600 | -12.6 / -6.48 |
| `scatter_rows_into` (`injective_circular`, `n=1024`) | `s=4` | 124 / 183 | 112 / 166 | -9.78 / -9.02 |
| `scatter_rows_into` (`injective_circular`, `n=1024`) | `s=16` | 1050 / 1660 | 1030 / 1630 | -2.16 / -1.71 |
| `scatter_rows_into` (`injective_circular`, `n=1024`) | `s=64` | 4040 / 6350 | 4030 / 6250 | -0.11 / -1.46 |
| `accumulate_rows_assign` (`repeated_circular`, `n=1024`) | `s=4` | 2380 / 4560 | 2370 / 4570 | -0.04 / +0.14 |
| `accumulate_rows_assign` (`repeated_circular`, `n=1024`) | `s=16` | 3390 / 7520 | 3410 / 8510 | +0.66 / +13.1 |
| `accumulate_rows_assign` (`repeated_circular`, `n=1024`) | `s=64` | 14900 / 32100 | 15400 / 32000 | +3.07 / -0.43 |
| `fibre` full scan (`sparse_puncture`) | 256 | 302 / 631 | 286 / 633 | -5.37 / +0.23 |
| `fibre` full scan (`sparse_puncture`) | 1024 | 1120 / 2460 | 1140 / 2430 | +1.27 / -1.19 |
| `fibre` full scan (`sparse_puncture`) | 4096 | 4400 / 9770 | 4300 / 9620 | -2.31 / -1.59 |
| `fibre` full scan (`repeated_circular`) | 256 | 368 / 698 | 375 / 707 | +1.96 / +1.36 |
| `fibre` full scan (`repeated_circular`) | 1024 | 1430 / 2750 | 1420 / 2750 | -0.44 / -0.24 |
| `fibre` full scan (`repeated_circular`) | 4096 | 5620 / 10900 | 5580 / 10800 | -0.64 / -0.40 |

## Unstable Cells

Under `setarch -R` across independent process invocations (`pub-1`..`pub-3`), the following cells exhibited bimodal or run-to-run spread exceeding 25% of the median due to microarchitectural placement, memory disambiguation, or 4K-aliasing shifts:

- `construct/from_perm/256/pccc`: Golden Cove `4060 / 2940 / 2980` ns; Willow Cove `5380 / 6170 / 7070` ns.
- `forward_gather/circular_select_f32/4096/ratematch`: Golden Cove `49.9 / 49.9 / 72.6` ns.
- `reverse_transfer/circular_fold_f64/4096/comnum_fec`: Golden Cove `4950 / 3310 / 3310` ns.
- `reverse_transfer/ldpc_depuncture_f32/1024/ratematch`: Golden Cove `35.4 / 30.5 / 26.3` ns.
- `reverse_transfer/qpp_deinterleave_f32/1024/comnum_fec_alloc`: Willow Cove `1130 / 656 / 655` ns.
- `reverse_transfer/qpp_deinterleave_f32/256/pccc`: Willow Cove `234 / 297 / 232` ns.
- `reverse_transfer/qpp_deinterleave_f32/4096/comnum_fec_alloc`: Golden Cove `1490 / 2010 / 1660` ns.
- `reverse_transfer/scatter_into/injective_circular/256`: Willow Cove `16.1 / 21.0 / 16.1` ns.
- `row_movement/gather_rows_into/qpp/s16`: Golden Cove candidate bimodal between `1155` ns (unaliased in prior session) and `2353–2480` ns (5-round diagnostic and final paired run); Willow Cove `5548` ns in final paired run vs `2382` ns in an earlier full run.
- `row_movement/scatter_rows_into/bijection_qpp/s16`: Golden Cove candidate `2407 / 1161 / 1153` ns (5-round diagnostic `2500` ns); Willow Cove candidate `5975 / 2361 / 5962` ns.
- `row_movement/gather_rows_into/qpp/s64` and `row_movement/scatter_rows_into/bijection_qpp/s64`: 4K/64K heap-offset aliasing between 256 KiB buffers (`s64` base/candidate flipped across sessions: Golden Cove `gather` `5628–7098` ns base vs `5213–7100` ns cand; Willow Cove `scatter` `9011–14569` ns base vs `9712–13794` ns cand).
- `scalar_gather/circular_repeat/4096`: Golden Cove `142` ns base vs `188` ns candidate (`188 / 188` in an earlier paired run).
- `scalar_gather/identity/1024`: Willow Cove `68.1 / 44.5 / 68.1` ns.
- `scalar_gather/identity/4096`: Willow Cove `142 / 309 / 308` ns base vs `309 / 153 / 308` ns candidate.

## Caveats & Measurement Details

- Competitor comparison tables reflect `ratematch` `0.1.0` (not re-run for `#6`) and report the median of three independent Criterion baseline medians (`pub-1`, `pub-2`, `pub-3`), each measured in single-threaded mode on an isolated CPU core under the exclusive host benchmark lock with ASLR disabled (`setarch -R`).
- `benches/schedules.rs` paired `#6` tables report same-session interleaved ABBAAB 3-round medians (`0.1.0` base vs unreleased `#6` candidate) measured on isolated cores under the exclusive host benchmark lock with `RAYON_NUM_THREADS=1` and `setarch -R`.
- `benches/compare/` verifies bit-exact equivalence (`verify_all()`) across all compared libraries before running Criterion measurement loops.
- `ratematch` `Schedule::construct` benchmarks build both the forward index map and the inverse fibre vector (`fibre_positions`), plus `fibre_offsets` on non-bijective schedules and canonical run metadata when compressed (`#6` omits trivial unit-fibre `fibre_offsets` on bijections and skips redundant run-table scans on bijective constructors whose run descriptors are proven unprofitable or derived directly from `block_order`). `comnum_fec` constructs only the forward permutation vector, and `aff3ct::tools::Interleaver_core_LTE` constructs forward + inverse LUTs in `uint32_t`.
