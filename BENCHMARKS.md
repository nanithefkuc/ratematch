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
| Crate | `ratematch` `0.1.0` (zero runtime dependencies; `default = []`) |
| Harness | Public-API suite `benches/schedules.rs` and standalone unpublished package `benches/compare/`, Criterion `0.8.2` |
| Build profile | `bench` (`lto = "thin"`, `codegen-units = 1`; AFF3CT C++17 built with `-O3`) |
| Execution | Single-threaded (`RAYON_NUM_THREADS=1`), exclusive host benchmark lock, isolated core pin, ASLR disabled (`setarch -R`) |
| Sampling | 20 samples/case/run, 500 ms warm-up, 1500 ms measurement window, 3 runs (`pub-1`..`pub-3`) |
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
| QPP (`qpp`) | 256 | 446 / 764 | 12300 / 21300 | 1490 / 2280 | — | 574 / 335 |
| QPP (`qpp`) | 1024 | 1700 / 2930 | 16700 / 32300 | 5680 / 8970 | — | 602 / 349 |
| QPP (`qpp`) | 4096 | 6680 / 11800 | 42200 / 87400 | 22600 / 35800 | — | 613 / 346 |
| Rectangular (`32` cols) | 256 | 312 / 520 | 191 / 362 | 335 / 535 | — | 819 / 492 |
| Rectangular (`32` cols) | 1024 | 1340 / 2200 | 761 / 1550 | 1310 / 2070 | — | 765 / 465 |
| Rectangular (`32` cols) | 4096 | 4920 / 8370 | 2980 / 5070 | 5240 / 8230 | — | 833 / 489 |
| From permutation (`permutation`) | 256 | 236 / 416 | — | — | 2890 / 5340 | 1090 / 615 |
| From permutation (`permutation`) | 1024 | 899 / 1540 | — | — | 12900 / 23600 | 1140 / 665 |
| From permutation (`permutation`) | 4096 | 3800 / 7800 | — | — | 68300 / 129000 | 1080 / 525 |

### Forward Scalar Gather

| Operation | Elements (`n`) | `ratematch` (`ns/op`) | `aff3ct` (`ns/op`) | `comnum-fec` (`ns/op`) | `pccc` (`ns/op`) | `ratematch` (`Melem/s`) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| QPP (`f32`) | 256 | 65.5 / 128 | 66.6 / 144 | 69.5 / 132 | 120 / 229 | 3910 / 2010 |
| QPP (`f32`) | 1024 | 229 / 474 | 230 / 515 | 241 / 495 | 447 / 879 | 4470 / 2160 |
| QPP (`f32`) | 4096 | 886 / 1890 | 891 / 2790 | 912 / 2020 | 2210 / 4210 | 4620 / 2170 |
| Circular select (`3n/4`, `f32`) | 256 | 51.1 / 98.9 | — | 55.8 / 102 | — | 3760 / 1940 |
| Circular select (`3n/4`, `f32`) | 1024 | 174 / 396 | — | 186 / 379 | — | 4410 / 1940 |
| Circular select (`3n/4`, `f32`) | 4096 | 665 / 1540 | — | 686 / 1450 | — | 4620 / 1990 |
| LDPC puncture (`3n/4`, `i32`) | 256 | 52.9 / 98.3 | 26.9 / 50.4 | — | — | 3630 / 1950 |
| LDPC puncture (`3n/4`, `i32`) | 1024 | 175 / 393 | 34.7 / 65.3 | — | — | 4390 / 1960 |
| LDPC puncture (`3n/4`, `i32`) | 4096 | 666 / 1680 | 86.8 / 203 | — | — | 4610 / 1830 |

Note: `comnum-fec` allocates a new output `Vec` on each `interleave`/`select`/`deinterleave` call, whereas `ratematch`, `aff3ct`, and `pccc` write into caller-provided buffers. `aff3ct::module::Puncturer_LDPC` copies 12 contiguous lifting blocks of size `Z = n/16` via block `std::copy`, whereas `ratematch::Schedule::keep` + `gather_into` traverses arbitrary coordinate-level index schedules.

### Reverse Scalar Scatter & Fold

| Operation | Elements (`n`) | `ratematch` (`ns/op`) | `aff3ct` (`ns/op`) | `comnum-fec` (`ns/op`) | `pccc` (`ns/op`) | `ratematch` (`Melem/s`) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| QPP deinterleave (`f32`) | 256 | 67.9 / 135 | 66.7 / 143 | 99.4 / 165 | 120 / 229 | 3770 / 1900 |
| QPP deinterleave (`f32`) | 1024 | 234 / 503 | 230 / 699 | 376 / 656 | 448 / 882 | 4380 / 2030 |
| QPP deinterleave (`f32`) | 4096 | 932 / 2270 | 895 / 2820 | 1580 / 2580 | 2200 / 4290 | 4400 / 1800 |
| Circular fold (`2n -> n`, `f64`) | 256 | 152 / 336 | — | 149 / 308 | — | 3360 / 1530 |
| Circular fold (`2n -> n`, `f64`) | 1024 | 578 / 1210 | — | 572 / 1210 | — | 3540 / 1690 |
| Circular fold (`2n -> n`, `f64`) | 4096 | 2900 / 5850 | — | 3760 / 6750 | — | 2820 / 1400 |
| LDPC depuncture (`3n/4 -> n`, `f32`) | 256 | 253 / 446 | 33.5 / 60.7 | — | — | 1010 / 574 |
| LDPC depuncture (`3n/4 -> n`, `f32`) | 1024 | 909 / 1690 | 42.7 / 88.7 | — | — | 1130 / 606 |
| LDPC depuncture (`3n/4 -> n`, `f32`) | 4096 | 3450 / 6610 | 105 / 221 | — | — | 1190 / 620 |

### Fixed-Stride Row Gather (`code_len = 1024`, `f32`)

| Stride (`q`) | `ratematch` (`ns/op`) | `aff3ct` (`ns/op`) | `ratematch` (`Melem/s`) | `aff3ct` (`Melem/s`) |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 1980 / 3100 | 416 / 924 | 2070 / 1320 | 9840 / 4430 |
| 16 | 2390 / 5780 | 2790 / 7860 | 6860 / 2830 | 5880 / 2080 |
| 64 | 6810 / 11000 | 6850 / 11800 | 9620 / 5940 | 9570 / 5530 |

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
| `Schedule::from_indices` | 256 / 1024 / 4096 | 487 / 1860 / 7360 *(Golden Cove)* · 812 / 3160 / 12500 *(Willow Cove)* | 526 / 551 / 556 *(GC)* · 315 / 324 / 327 *(WC)* |
| `Schedule::keep` (`3n/4`) | 256 / 1024 / 4096 | 622 / 2410 / 9320 *(GC)* · 999 / 3820 / 15100 *(WC)* | 412 / 424 / 439 *(GC)* · 256 / 268 / 271 *(WC)* |
| `Schedule::circular` (`3n/2`) | 256 / 1024 / 4096 | 952 / 3670 / 14400 *(GC)* · 1670 / 6380 / 27900 *(WC)* | 269 / 279 / 285 *(GC)* · 153 / 161 / 147 *(WC)* |
| `interleave::rectangular` (`32` cols) | 256 / 1024 / 4096 | 311 / 1210 / 4960 *(GC)* · 520 / 2090 / 8340 *(WC)* | 822 / 843 / 826 *(GC)* · 493 / 491 / 491 *(WC)* |
| `interleave::permuted_columns` (`32` cols) | 256 / 1024 / 4096 | 364 / 1260 / 5010 *(GC)* · 631 / 2060 / 8690 *(WC)* | 704 / 810 / 818 *(GC)* · 405 / 497 / 471 *(WC)* |
| `interleave::triangular` | 256 / 1024 / 4096 | 324 / 1230 / 4930 *(GC)* · 600 / 2350 / 9050 *(WC)* | 791 / 830 / 830 *(GC)* · 427 / 435 / 452 *(WC)* |
| `interleave::bit_reversal` | 256 / 1024 / 4096 | 443 / 1690 / 6600 *(GC)* · 946 / 3670 / 14400 *(WC)* | 578 / 607 / 621 *(GC)* · 271 / 279 / 285 *(WC)* |
| `interleave::qpp` | 256 / 1024 / 4096 | 432 / 1720 / 6710 *(GC)* · 764 / 2950 / 11700 *(WC)* | 593 / 597 / 610 *(GC)* · 335 / 348 / 349 *(WC)* |
| `Schedule::then` (`qpp -> circular`) | 256 / 1024 / 4096 | 446 / 1740 / 7290 *(GC)* · 776 / 3040 / 12400 *(WC)* | 430 / 442 / 421 *(GC)* · 247 / 252 / 247 *(WC)* |
| `Schedule::then` (`permuted_cols -> repeat`) | 256 / 1024 / 4096 | 869 / 3420 / 19400 *(GC)* · 1570 / 6320 / 33500 *(WC)* | 589 / 599 / 423 *(GC)* · 326 / 324 / 244 *(WC)* |

### Prepared Transfers & Fibre Scans (`benches/schedules.rs`)

| Operation | Shape | Latency (`ns/op`) | Throughput (`Melem/s`) |
| --- | --- | ---: | ---: |
| `gather_into` (`identity`, `f32`) | 256 / 1024 / 4096 | 65.5 / 229 / 894 *(GC)* · 128 / 473 / 1860 *(WC)* | 3910 / 4460 / 4580 *(GC)* · 2000 / 2160 / 2210 *(WC)* |
| `gather_into` (`circular_puncture`, `3n/4`) | 256 / 1024 / 4096 | 51.9 / 175 / 666 *(GC)* · 98.4 / 358 / 1400 *(WC)* | 3700 / 4390 / 4610 *(GC)* · 1950 / 2150 / 2200 *(WC)* |
| `gather_into` (`circular_repeat`, `2n`) | 256 / 1024 / 4096 | 120 / 448 / 1820 *(GC)* · 244 / 934 / 3900 *(WC)* | 4280 / 4570 / 4500 *(GC)* · 2100 / 2190 / 2100 *(WC)* |
| `scatter_into` (`bijection_qpp`, `f32`) | 256 / 1024 / 4096 | 116 / 234 / 1320 *(GC)* · 133 / 736 / 2330 *(WC)* | 2200 / 4370 / 3110 *(GC)* · 1930 / 1390 / 1760 *(WC)* |
| `scatter_into` (`injective_circular`, `3n/4`) | 256 / 1024 / 4096 | 237 / 897 / 3440 *(GC)* · 435 / 1650 / 6620 *(WC)* | 1080 / 1140 / 1190 *(GC)* · 588 / 620 / 619 *(WC)* |
| `fold_into` (`repeated_circular`, `2n`, `f32`) | 256 / 1024 / 4096 | 175 / 688 / 2520 *(GC)* · 302 / 1180 / 4830 *(WC)* | 2920 / 2980 / 3250 *(GC)* · 1700 / 1730 / 1690 *(WC)* |
| `accumulate_assign` (`harq_3rounds`, `3n/2`, `f32`) | 256 / 1024 / 4096 | 131 / 461 / 1830 *(GC)* · 263 / 936 / 3780 *(WC)* | 2940 / 3330 / 3360 *(GC)* · 1460 / 1640 / 1620 *(WC)* |
| `gather_rows_into` (`qpp`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 1880 / 2430 / 7000 *(GC)* · 3100 / 6320 / 13900 *(WC)* | 2180 / 6730 / 9370 *(GC)* · 1320 / 2590 / 4710 *(WC)* |
| `scatter_rows_into` (`bijection_qpp`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 2090 / 1950 / 6360 *(GC)* · 3130 / 6190 / 11000 *(WC)* | 1960 / 8400 / 10300 *(GC)* · 1310 / 2650 / 5950 *(WC)* |
| `scatter_rows_into` (`injective_circular`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 2490 / 2270 / 5780 *(GC)* · 3940 / 5590 / 10700 *(WC)* | 1640 / 7220 / 11300 *(GC)* · 1040 / 2930 / 6110 *(WC)* |
| `accumulate_rows_assign` (`repeated_circular`, `n=1024`, `s=4/16/64`) | 4 / 16 / 64 | 3000 / 3930 / 16000 *(GC)* · 6100 / 7640 / 30200 *(WC)* | 2730 / 8350 / 8170 *(GC)* · 1340 / 4290 / 4350 *(WC)* |
| `fibre` full scan (`sparse_puncture`) | 256 / 1024 / 4096 | 300 / 1120 / 4400 *(GC)* · 634 / 2460 / 9770 *(WC)* | 853 / 916 / 931 *(GC)* · 404 / 416 / 419 *(WC)* |
| `fibre` full scan (`repeated_circular`) | 256 / 1024 / 4096 | 367 / 1430 / 5620 *(GC)* · 701 / 2760 / 10900 *(WC)* | 698 / 715 / 729 *(GC)* · 365 / 372 / 376 *(WC)* |

## Unstable Cells

Under `setarch -R` across independent process invocations (`pub-1`..`pub-3`), the following cells exhibited bimodal spread exceeding 25% of the median due to heap placement / store-to-load forwarding phase shifts on scattered writes or repeated folds:

- `reverse_transfer/scatter_into/bijection_qpp/1024`: Golden Cove `234 / 446 / 234` ns; Willow Cove `489 / 736 / 888` ns.
- `reverse_transfer/scatter_into/bijection_qpp/4096`: Golden Cove `1020 / 1320 / 2630` ns; Willow Cove `2330 / 3060 / 1990` ns.
- `reverse_transfer/qpp_deinterleave_f32/4096/ratematch`: Golden Cove `906 / 1460 / 932` ns.
- `reverse_transfer/qpp_deinterleave_f32/4096/aff3ct`: Golden Cove `1330 / 895 / 889` ns.
- `reverse_transfer/qpp_deinterleave_f32/1024/aff3ct`: Willow Cove `515 / 699 / 699` ns.
- `reverse_transfer/qpp_deinterleave_f32/256/comnum_fec_alloc` & `1024/comnum_fec_alloc`: Golden Cove `99.4 / 312 / 99.4` ns (`n=256`); Willow Cove `1010 / 656 / 655` ns (`n=1024`).
- `forward_gather/qpp_f32/256/pccc`: Golden Cove `120 / 179 / 119` ns.
- `reverse_transfer/fold_into/repeated_circular/{256, 1024}`: Golden Cove `175 / 173 / 233` ns (`n=256`) and `905 / 684 / 688` ns (`n=1024`).
- `compose_and_fibre/then/{qpp_circular/256, permuted_cols_repeat/1024}`: Golden Cove `446 / 441 / 565` ns and `3300 / 3420 / 4260` ns.
- `row_movement/accumulate_rows_assign/repeated_circular/s4`: Willow Cove `7520 / 5780 / 6100` ns.
- `row_movement/scatter_rows_into/injective_circular/s16`: Willow Cove `5590 / 7780 / 5590` ns.

## Caveats & Measurement Details

- Every cell reports the median of three independent Criterion baseline medians (`pub-1`, `pub-2`, `pub-3`), each measured in single-threaded mode on an isolated CPU core under the exclusive host benchmark lock with ASLR disabled (`setarch -R`).
- `benches/compare/` verifies bit-exact equivalence (`verify_all()`) across all compared libraries before running Criterion measurement loops.
- `ratematch` `Schedule::construct` benchmarks build both the forward index map and the eager 3-vector CSR inverse fibre structure (`fibre_offsets` and `fibre_positions`), whereas `comnum_fec` constructs only the forward permutation vector (and `aff3ct::tools::Interleaver_core_LTE` constructs forward + inverse LUTs in `uint32_t`).
