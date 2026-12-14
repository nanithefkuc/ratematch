//! Public-API benchmarks for `ratematch` schedule construction, scalar
//! transfers, fixed-stride row transfers, composition, and inverse fibre access.

#![forbid(unsafe_code)]

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use ratematch::interleave::{self, Padding};
use ratematch::schedule::Schedule;

const SIZES: [usize; 3] = [256, 1024, 4096];
const ROW_CODE_LEN: usize = 1024;
const ROW_STRIDES: [usize; 3] = [4, 16, 64];

/// 3GPP TS 38.212 Table 5.4.1.1-1 sub-block interleaver column permutation.
const SUBBLOCK_COLS_32: [u32; 32] = [
    0, 1, 2, 4, 3, 5, 6, 7, 8, 16, 9, 17, 10, 18, 11, 19, 12, 20, 13, 21, 14, 22, 15, 23, 24, 25,
    26, 28, 27, 29, 30, 31,
];

/// 3GPP TS 36.212 Table 5.1.3-3 LTE QPP `(f1, f2)` parameters for benchmark sizes.
fn lte_qpp_params(len: usize) -> (u32, u32) {
    match len {
        256 => (15, 32),
        1024 => (31, 64),
        4096 => (31, 64),
        _ => panic!("unsupported LTE QPP benchmark block size {len}"),
    }
}

fn make_f32(len: usize, seed: u64) -> Vec<f32> {
    (0..len)
        .map(|i| (((i as u64 * 29 + seed) % 241) as f32 - 120.0) * 0.125)
        .collect()
}

fn make_skip_prefix(n: usize) -> Vec<u32> {
    let count = u32::try_from(n / 16).expect("skip prefix fits in u32");
    (0..count).collect()
}

fn make_kept_three_quarters(n: usize) -> Vec<u32> {
    let bound = u32::try_from(n).expect("domain fits in u32");
    (0..bound).filter(|&i| i % 4 != 3).collect()
}

fn make_non_injective_indices(n: usize) -> Vec<u32> {
    let target_span = (n * 3) / 4;
    (0..n)
        .map(|j| u32::try_from((j * 7 + 3) % target_span).expect("index fits in u32"))
        .collect()
}

fn bench_construct(c: &mut Criterion) {
    let mut group = c.benchmark_group("construct");

    for &n in &SIZES {
        group.throughput(Throughput::Elements(n as u64));

        let raw_indices = make_non_injective_indices(n);
        group.bench_function(format!("from_indices/{n}"), |b| {
            b.iter(|| {
                black_box(Schedule::from_indices(black_box(n), black_box(&raw_indices)).unwrap())
            });
        });

        let kept = make_kept_three_quarters(n);
        group.bench_function(format!("keep/{n}"), |b| {
            b.iter(|| black_box(Schedule::keep(black_box(n), black_box(&kept)).unwrap()));
        });

        let skip = make_skip_prefix(n);
        let circ_len = n + n / 2;
        group.bench_function(format!("circular/{n}"), |b| {
            b.iter(|| {
                black_box(
                    Schedule::circular(
                        black_box(n),
                        black_box(n / 8),
                        black_box(circ_len),
                        black_box(&skip),
                    )
                    .unwrap(),
                )
            });
        });

        group.bench_function(format!("rectangular/{n}"), |b| {
            b.iter(|| {
                black_box(interleave::rectangular(black_box(n), 32, Padding::Trailing).unwrap())
            });
        });

        group.bench_function(format!("permuted_columns/{n}"), |b| {
            b.iter(|| {
                black_box(
                    interleave::permuted_columns(
                        black_box(n),
                        black_box(&SUBBLOCK_COLS_32),
                        Padding::Trailing,
                    )
                    .unwrap(),
                )
            });
        });

        group.bench_function(format!("triangular/{n}"), |b| {
            b.iter(|| black_box(interleave::triangular(black_box(n)).unwrap()));
        });

        group.bench_function(format!("bit_reversal/{n}"), |b| {
            b.iter(|| black_box(interleave::bit_reversal(black_box(n)).unwrap()));
        });

        let (f1, f2) = lte_qpp_params(n);
        group.bench_function(format!("qpp/{n}"), |b| {
            b.iter(|| black_box(interleave::qpp(black_box(n), f1, f2).unwrap()));
        });
    }

    group.finish();
}

fn bench_scalar_gather(c: &mut Criterion) {
    let mut group = c.benchmark_group("scalar_gather");

    for &n in &SIZES {
        let src = make_f32(n, 17);
        let skip = make_skip_prefix(n);
        let (f1, f2) = lte_qpp_params(n);

        let id_sched = Schedule::identity(n).unwrap();
        let qpp_sched = interleave::qpp(n, f1, f2).unwrap();
        let punc_sched = Schedule::circular(n, n / 8, (n * 3) / 4, &skip).unwrap();
        let rep_sched = Schedule::circular(n, n / 8, n * 2, &skip).unwrap();

        let mut out_id = vec![0.0f32; id_sched.tx_len()];
        group.throughput(Throughput::Elements(id_sched.tx_len() as u64));
        group.bench_function(format!("identity/{n}"), |b| {
            b.iter(|| id_sched.gather_into(black_box(&src), black_box(&mut out_id)));
        });

        let mut out_qpp = vec![0.0f32; qpp_sched.tx_len()];
        group.throughput(Throughput::Elements(qpp_sched.tx_len() as u64));
        group.bench_function(format!("qpp/{n}"), |b| {
            b.iter(|| qpp_sched.gather_into(black_box(&src), black_box(&mut out_qpp)));
        });

        let mut out_punc = vec![0.0f32; punc_sched.tx_len()];
        group.throughput(Throughput::Elements(punc_sched.tx_len() as u64));
        group.bench_function(format!("circular_puncture/{n}"), |b| {
            b.iter(|| punc_sched.gather_into(black_box(&src), black_box(&mut out_punc)));
        });

        let mut out_rep = vec![0.0f32; rep_sched.tx_len()];
        group.throughput(Throughput::Elements(rep_sched.tx_len() as u64));
        group.bench_function(format!("circular_repeat/{n}"), |b| {
            b.iter(|| rep_sched.gather_into(black_box(&src), black_box(&mut out_rep)));
        });
    }

    group.finish();
}

fn bench_reverse_transfer(c: &mut Criterion) {
    let mut group = c.benchmark_group("reverse_transfer");

    for &n in &SIZES {
        let skip = make_skip_prefix(n);
        let (f1, f2) = lte_qpp_params(n);

        let qpp_sched = interleave::qpp(n, f1, f2).unwrap();
        let punc_sched = Schedule::circular(n, n / 8, (n * 3) / 4, &skip).unwrap();
        let rep_sched = Schedule::circular(n, n / 8, n * 2, &skip).unwrap();

        let rx_qpp = make_f32(qpp_sched.tx_len(), 23);
        let rx_punc = make_f32(punc_sched.tx_len(), 31);
        let rx_rep = make_f32(rep_sched.tx_len(), 43);
        let mut out_mother = vec![0.0f32; n];

        group.throughput(Throughput::Elements(n as u64));
        group.bench_function(format!("scatter_into/bijection_qpp/{n}"), |b| {
            b.iter(|| {
                qpp_sched.scatter_into(black_box(&rx_qpp), 0.0f32, black_box(&mut out_mother));
            });
        });

        group.bench_function(format!("scatter_into/injective_circular/{n}"), |b| {
            b.iter(|| {
                punc_sched.scatter_into(black_box(&rx_punc), 0.0f32, black_box(&mut out_mother));
            });
        });

        group.throughput(Throughput::Elements(rep_sched.tx_len() as u64));
        group.bench_function(format!("fold_into/repeated_circular/{n}"), |b| {
            b.iter(|| {
                rep_sched.fold_into(
                    black_box(&rx_rep),
                    black_box(&mut out_mother),
                    |_| 0.0f32,
                    |acc, &v| *acc += v,
                );
            });
        });

        let rv_len = n / 2;
        let rv0 = Schedule::circular(n, 0, rv_len, &skip).unwrap();
        let rv1 = Schedule::circular(n, n / 3, rv_len, &skip).unwrap();
        let rv2 = Schedule::circular(n, (2 * n) / 3, rv_len, &skip).unwrap();
        let rx_rv0 = make_f32(rv_len, 53);
        let rx_rv1 = make_f32(rv_len, 61);
        let rx_rv2 = make_f32(rv_len, 71);
        let prior = make_f32(n, 79);
        let mut acc = prior.clone();

        group.throughput(Throughput::Elements(
            (rv0.tx_len() + rv1.tx_len() + rv2.tx_len()) as u64,
        ));
        group.bench_function(format!("accumulate_assign/harq_3rounds/{n}"), |b| {
            b.iter(|| {
                acc.copy_from_slice(&prior);
                rv0.accumulate_assign(black_box(&rx_rv0), black_box(&mut acc), |slot, &v| {
                    *slot += v;
                });
                rv1.accumulate_assign(black_box(&rx_rv1), black_box(&mut acc), |slot, &v| {
                    *slot += v;
                });
                rv2.accumulate_assign(black_box(&rx_rv2), black_box(&mut acc), |slot, &v| {
                    *slot += v;
                });
            });
        });
    }

    group.finish();
}

fn bench_row_movement(c: &mut Criterion) {
    let mut group = c.benchmark_group("row_movement");

    let skip = make_skip_prefix(ROW_CODE_LEN);
    let (f1, f2) = lte_qpp_params(ROW_CODE_LEN);
    let qpp_sched = interleave::qpp(ROW_CODE_LEN, f1, f2).unwrap();
    let punc_sched = Schedule::circular(
        ROW_CODE_LEN,
        ROW_CODE_LEN / 8,
        (ROW_CODE_LEN * 3) / 4,
        &skip,
    )
    .unwrap();
    let rep_sched =
        Schedule::circular(ROW_CODE_LEN, ROW_CODE_LEN / 8, ROW_CODE_LEN * 2, &skip).unwrap();

    for &stride in &ROW_STRIDES {
        let src_rows = make_f32(ROW_CODE_LEN * stride, 101);
        let mut tx_qpp_rows = vec![0.0f32; qpp_sched.tx_len() * stride];
        let mut out_mother_rows = vec![0.0f32; ROW_CODE_LEN * stride];
        let fill_row = vec![0.0f32; stride];

        group.throughput(Throughput::Elements((qpp_sched.tx_len() * stride) as u64));
        group.bench_function(format!("gather_rows_into/qpp/s{stride}"), |b| {
            b.iter(|| {
                qpp_sched.gather_rows_into(
                    black_box(&src_rows),
                    stride,
                    black_box(&mut tx_qpp_rows),
                );
            });
        });

        let rx_qpp_rows = make_f32(qpp_sched.tx_len() * stride, 113);
        group.throughput(Throughput::Elements((ROW_CODE_LEN * stride) as u64));
        group.bench_function(format!("scatter_rows_into/bijection_qpp/s{stride}"), |b| {
            b.iter(|| {
                qpp_sched.scatter_rows_into(
                    black_box(&rx_qpp_rows),
                    stride,
                    black_box(&fill_row),
                    black_box(&mut out_mother_rows),
                );
            });
        });

        let rx_punc_rows = make_f32(punc_sched.tx_len() * stride, 127);
        group.bench_function(
            format!("scatter_rows_into/injective_circular/s{stride}"),
            |b| {
                b.iter(|| {
                    punc_sched.scatter_rows_into(
                        black_box(&rx_punc_rows),
                        stride,
                        black_box(&fill_row),
                        black_box(&mut out_mother_rows),
                    );
                });
            },
        );

        let rx_rep_rows = make_f32(rep_sched.tx_len() * stride, 139);
        let init_acc = make_f32(ROW_CODE_LEN * stride, 149);
        let mut acc_rows = init_acc.clone();

        group.throughput(Throughput::Elements((rep_sched.tx_len() * stride) as u64));
        group.bench_function(
            format!("accumulate_rows_assign/repeated_circular/s{stride}"),
            |b| {
                b.iter(|| {
                    acc_rows.copy_from_slice(&init_acc);
                    rep_sched.accumulate_rows_assign(
                        black_box(&rx_rep_rows),
                        stride,
                        black_box(&mut acc_rows),
                        |dst, src| {
                            for (d, &s) in dst.iter_mut().zip(src) {
                                *d += s;
                            }
                        },
                    );
                });
            },
        );
    }

    group.finish();
}

fn bench_compose_and_fibre(c: &mut Criterion) {
    let mut group = c.benchmark_group("compose_and_fibre");

    for &n in &SIZES {
        let skip = make_skip_prefix(n);
        let (f1, f2) = lte_qpp_params(n);
        let qpp_sched = interleave::qpp(n, f1, f2).unwrap();
        let perm_cols_sched =
            interleave::permuted_columns(n, &SUBBLOCK_COLS_32, Padding::Trailing).unwrap();
        let punc_sched = Schedule::circular(n, n / 8, (n * 3) / 4, &skip).unwrap();
        let rep_sched = Schedule::circular(n, n / 8, n * 2, &skip).unwrap();

        group.throughput(Throughput::Elements(punc_sched.tx_len() as u64));
        group.bench_function(format!("then/qpp_circular/{n}"), |b| {
            b.iter(|| black_box(qpp_sched.then(black_box(&punc_sched)).unwrap()));
        });

        group.throughput(Throughput::Elements(rep_sched.tx_len() as u64));
        group.bench_function(format!("then/permuted_cols_repeat/{n}"), |b| {
            b.iter(|| black_box(perm_cols_sched.then(black_box(&rep_sched)).unwrap()));
        });

        group.throughput(Throughput::Elements(n as u64));
        group.bench_function(format!("fibre_scan/sparse_puncture/{n}"), |b| {
            b.iter(|| {
                let mut sum = 0u64;
                for i in 0..n {
                    for &pos in black_box(&punc_sched).fibre(i) {
                        sum = sum.wrapping_add(u64::from(pos));
                    }
                }
                black_box(sum)
            });
        });

        group.bench_function(format!("fibre_scan/repeated_circular/{n}"), |b| {
            b.iter(|| {
                let mut sum = 0u64;
                for i in 0..n {
                    for &pos in black_box(&rep_sched).fibre(i) {
                        sum = sum.wrapping_add(u64::from(pos));
                    }
                }
                black_box(sum)
            });
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_construct,
    bench_scalar_gather,
    bench_reverse_transfer,
    bench_row_movement,
    bench_compose_and_fibre
);
criterion_main!(benches);
