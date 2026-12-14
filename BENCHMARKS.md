# Benchmarks

## How to Read These Results

- Host order: `Golden Cove / Willow Cove`. Each cell reports independent per-host medians across three runs (`pub-1`..`pub-3`), not paired ratios.
- Direction: higher `Melem/s` is better; lower `ns/op` and `µs/op` are better.
- Element accounting: `Melem/s` (`10^6` elements/s) divides the block length (`n`), transmitted length (`tx_len`), or `code_len * stride` by the median wall-clock duration.
- Precision: three significant figures, aggregated as the median of three independent Criterion baseline medians.

## Hosts & Provenance

| Host | CPU | OS | Rust | C++ Compiler | Pinned Core |
| --- | --- | --- | --- | --- | --- |
| Golden Cove | 12th Gen Intel Core i7-12700K | Linux 7.2.6-1-cachyos | 1.100.1 (20ddd0171 2026-11-25) | GCC 16.2.1 | CPU 8 (isolated) |
| Willow Cove | 11th Gen Intel Core i5-1135G7 | Linux 7.2.7-arch1-1 | 1.100.1 (20ddd0171 2026-11-25) | GCC 16.2.1 | CPU 3 (isolated) |

| Setting | Value |
| --- | --- |
| Crate | `ratematch` `0.1.0` (`v0` development line; zero runtime dependencies; `default = []`) |
| Harness | Public-API suite `benches/schedules.rs` and standalone unpublished package `benches/compare/`, Criterion `0.8.2` |
| Build profile | `bench` (`lto = "thin"`, `codegen-units = 1`; AFF3CT C++17 built with `-O3`) |
| Execution | Single-threaded (`RAYON_NUM_THREADS=1`), exclusive host benchmark lock, isolated core pin, ASLR disabled (`setarch -R`) |
| Sampling | `benches/compare`: 20 samples/case/run, 500 ms warm-up, 1500 ms measurement window; `benches/schedules.rs`: 500 ms warm-up, 1500 ms measurement window; 3 runs (`pub-1`..`pub-3`) |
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

### Schedule Construction & Composition (`benches/schedules.rs`)

| Operation | Elements (`n`) | Latency (`ns/op`) | Throughput (`Melem/s`) |
| --- | ---: | ---: | ---: |
| `Schedule::from_indices` | 256 / 1024 / 4096 | 505 / 1940 / 7690 *(GC)* · 860 / 3230 / 13000 *(WC)* | 507 / 529 / 532 *(GC)* · 298 / 317 / 315 *(WC)* |
| `Schedule::keep` (`3n/4`) | 256 / 1024 / 4096 | 645 / 2470 / 9630 *(GC)* · 1080 / 4020 / 15600 *(WC)* | 397 / 415 / 425 *(GC)* · 237 / 255 / 262 *(WC)* |
| `Schedule::circular` (`3n/2`) | 256 / 1024 / 4096 | 1070 / 3690 / 14800 *(GC)* · 1820 / 6690 / 28900 *(WC)* | 240 / 277 / 276 *(GC)* · 140 / 153 / 142 *(WC)* |
| `interleave::rectangular` (`32` cols) | 256 / 1024 / 4096 | 218 / 903 / 3240 *(GC)* · 428 / 1550 / 5720 *(WC)* | 1170 / 1130 / 1260 *(GC)* · 599 / 662 / 716 *(WC)* |
| `interleave::permuted_columns` (`32` cols) | 256 / 1024 / 4096 | 268 / 867 / 3310 *(GC)* · 476 / 1450 / 5840 *(WC)* | 956 / 1180 / 1240 *(GC)* · 538 / 705 / 701 *(WC)* |
| `interleave::triangular` | 256 / 1024 / 4096 | 228 / 839 / 3250 *(GC)* · 462 / 1700 / 6030 *(WC)* | 1120 / 1220 / 1260 *(GC)* · 554 / 601 / 679 *(WC)* |
| `interleave::bit_reversal` | 256 / 1024 / 4096 | 332 / 1280 / 4770 *(GC)* · 786 / 3020 / 11400 *(WC)* | 771 / 800 / 858 *(GC)* · 326 / 339 / 359 *(WC)* |
| `interleave::qpp` | 256 / 1024 / 4096 | 340 / 1330 / 5130 *(GC)* · 634 / 2360 / 9020 *(WC)* | 752 / 768 / 798 *(GC)* · 404 / 435 / 454 *(WC)* |
| `Schedule::then` (`qpp -> circular`) | 256 / 1024 / 4096 | 464 / 1910 / 7390 *(GC)* · 820 / 3210 / 12700 *(WC)* | 414 / 402 / 416 *(GC)* · 234 / 239 / 241 *(WC)* |
| `Schedule::then` (`permuted_cols -> repeat`) | 256 / 1024 / 4096 | 994 / 3700 / 19700 *(GC)* · 1660 / 6670 / 33400 *(WC)* | 515 / 553 / 415 *(GC)* · 308 / 307 / 245 *(WC)* |

### Prepared Transfers & Fibre Scans (`benches/schedules.rs`)

| Operation | Shape | Latency (`ns/op`) | Throughput (`Melem/s`) |
| --- | --- | ---: | ---: |
| `gather_into` (`identity`, `f32`) | 256 / 1024 / 4096 | 7.90 / 20.7 / 92.9 *(GC)* · 15.8 / 68.1 / 140 *(WC)* | 32400 / 49500 / 44100 *(GC)* · 16200 / 15000 / 29200 *(WC)* |
| `gather_into` (`circular_puncture`, `3n/4`) | 256 / 1024 / 4096 | 7.58 / 21.0 / 49.6 *(GC)* · 14.8 / 39.5 / 80.2 *(WC)* | 25300 / 36600 / 62000 *(GC)* · 13000 / 19500 / 38300 *(WC)* |
| `gather_into` (`circular_repeat`, `2n`) | 256 / 1024 / 4096 | 16.1 / 41.2 / 186 *(GC)* · 30.1 / 115 / 273 *(WC)* | 31800 / 49700 / 44000 *(GC)* · 17000 / 17800 / 30000 *(WC)* |
| `scatter_into` (`bijection_qpp`, `f32`) | 256 / 1024 / 4096 | 57.1 / 221 / 919 *(GC)* · 118 / 439 / 1750 *(WC)* | 4490 / 4630 / 4460 *(GC)* · 2160 / 2340 / 2340 *(WC)* |
| `scatter_into` (`injective_circular`, `3n/4`) | 256 / 1024 / 4096 | 9.40 / 25.1 / 87.0 *(GC)* · 16.1 / 51.6 / 117 *(WC)* | 27200 / 40900 / 47100 *(GC)* · 15900 / 19800 / 34900 *(WC)* |
| `fold_into` (`repeated_circular`, `2n`, `f32`) | 256 / 1024 / 4096 | 35.0 / 136 / 477 *(GC)* · 74.4 / 236 / 932 *(WC)* | 14600 / 15000 / 17200 *(GC)* · 6880 / 8690 / 8790 *(WC)* |
| `accumulate_assign` (`harq_3rounds`, `3n/2`, `f32`) | 256 / 1024 / 4096 | 34.3 / 116 / 523 *(GC)* · 73.0 / 247 / 1000 *(WC)* | 11200 / 13200 / 11700 *(GC)* · 5260 / 6220 / 6120 *(WC)* |
| `gather_rows_into` (`qpp`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 2100 / 2260 / 5590 *(GC)* · 3260 / 5390 / 11000 *(WC)* | 1950 / 7250 / 11700 *(GC)* · 1260 / 3040 / 5980 *(WC)* |
| `scatter_rows_into` (`bijection_qpp`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 2100 / 2010 / 7900 *(GC)* · 3070 / 6820 / 14300 *(WC)* | 1950 / 8170 / 8290 *(GC)* · 1330 / 2400 / 4580 *(WC)* |
| `scatter_rows_into` (`injective_circular`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 113 / 1050 / 4010 *(GC)* · 178 / 1670 / 6320 *(WC)* | 36100 / 15600 / 16300 *(GC)* · 23000 / 9840 / 10400 *(WC)* |
| `accumulate_rows_assign` (`repeated_circular`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 2370 / 3430 / 15200 *(GC)* · 4560 / 7720 / 31300 *(WC)* | 3450 / 9570 / 8600 *(GC)* · 1800 / 4250 / 4190 *(WC)* |
| `fibre` full scan (`sparse_puncture`) | 256 / 1024 / 4096 | 301 / 1120 / 4400 *(GC)* · 631 / 2340 / 9770 *(WC)* | 851 / 911 / 930 *(GC)* · 406 / 437 / 419 *(WC)* |
| `fibre` full scan (`repeated_circular`) | 256 / 1024 / 4096 | 367 / 1430 / 5630 *(GC)* · 724 / 2750 / 10900 *(WC)* | 698 / 716 / 728 *(GC)* · 354 / 372 / 376 *(WC)* |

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
- `scalar_gather/identity/1024`: Willow Cove `68.1 / 44.5 / 68.1` ns.

## Caveats & Measurement Details

- Every cell reports the median of three independent Criterion baseline medians (`pub-1`, `pub-2`, `pub-3`), each measured in single-threaded mode on an isolated CPU core under the exclusive host benchmark lock with ASLR disabled (`setarch -R`).
- `benches/compare/` verifies bit-exact equivalence (`verify_all()`) across all compared libraries before running Criterion measurement loops.
- `ratematch` `Schedule::construct` benchmarks build both the forward index map and the eager 3-vector CSR inverse fibre structure (`fibre_offsets` and `fibre_positions`) plus canonical run metadata when compressed, whereas `comnum_fec` constructs only the forward permutation vector (and `aff3ct::tools::Interleaver_core_LTE` constructs forward + inverse LUTs in `uint32_t`).
