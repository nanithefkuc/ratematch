//! Criterion benchmark suite comparing `ratematch` against permissive
//! competitors (`aff3ct`, `comnum-fec`, `pccc`).

#![forbid(unsafe_code)]

use std::hint::black_box;
use std::time::Duration;

use comnum_fec::interleaving::Interleaver as ComnumInterleaver;
use comnum_fec::puncture::BitSelection as ComnumBitSelection;
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use pccc::Interleaver as PcccInterleaver;
use ratematch::interleave::{self, Padding};
use ratematch::schedule::Schedule;
use ratematch_compare::{
    Aff3ctInterleaver, Aff3ctPuncturerLdpc, ROW_CODE_LEN, ROW_STRIDES, SIZES, aff3ct_build_lte,
    aff3ct_build_row_col, ldpc_kept_indices, ldpc_puncture_pattern_16, lte_qpp_params, make_f32,
    make_f64, make_i32, make_skip_prefix, verify_all,
};

fn panel1_construct(c: &mut Criterion) {
    let mut group = c.benchmark_group("construct");

    for &n in &SIZES {
        group.throughput(Throughput::Elements(n as u64));
        let (f1, f2) = lte_qpp_params(n);

        group.bench_function(format!("qpp/{n}/ratematch"), |b| {
            b.iter(|| black_box(interleave::qpp(black_box(n), f1, f2).unwrap()));
        });
        group.bench_function(format!("qpp/{n}/aff3ct"), |b| {
            b.iter(|| black_box(aff3ct_build_lte(black_box(n), None)));
        });
        group.bench_function(format!("qpp/{n}/comnum_fec"), |b| {
            b.iter(|| {
                black_box(ComnumInterleaver::qpp(black_box(n), f1 as usize, f2 as usize).unwrap())
            });
        });

        group.bench_function(format!("rectangular_32cols/{n}/ratematch"), |b| {
            b.iter(|| {
                black_box(interleave::rectangular(black_box(n), 32, Padding::Trailing).unwrap())
            });
        });
        group.bench_function(format!("rectangular_32cols/{n}/aff3ct"), |b| {
            b.iter(|| black_box(aff3ct_build_row_col(black_box(n), 32, None)));
        });
        group.bench_function(format!("rectangular_32cols/{n}/comnum_fec"), |b| {
            b.iter(|| black_box(ComnumInterleaver::block(black_box(n / 32), 32)));
        });

        let qpp_sched = interleave::qpp(n, f1, f2).unwrap();
        let perm_u32 = qpp_sched.tx_to_code().to_vec();
        let perm_usize: Vec<usize> = perm_u32.iter().map(|&x| x as usize).collect();

        group.bench_function(format!("from_perm/{n}/ratematch"), |b| {
            b.iter(|| black_box(Schedule::permutation(black_box(&perm_u32)).unwrap()));
        });
        group.bench_function(format!("from_perm/{n}/pccc"), |b| {
            b.iter(|| black_box(PcccInterleaver::new(black_box(&perm_usize)).unwrap()));
        });
    }

    group.finish();
}

fn panel2_forward_gather(c: &mut Criterion) {
    let mut group = c.benchmark_group("forward_gather");
    let pattern = ldpc_puncture_pattern_16();

    for &n in &SIZES {
        let (f1, f2) = lte_qpp_params(n);
        let qpp_sched = interleave::qpp(n, f1, f2).unwrap();
        let comnum_qpp = ComnumInterleaver::qpp(n, f1 as usize, f2 as usize).unwrap();
        let perm_usize: Vec<usize> = qpp_sched.tx_to_code().iter().map(|&x| x as usize).collect();
        let pccc_itl = PcccInterleaver::new(&perm_usize).unwrap();
        let mut aff_itl = Aff3ctInterleaver::new_lte(n, 1);

        let src_f32 = make_f32(n, 17);
        let mut out_f32 = vec![0.0f32; n];
        let mut pccc_out = Vec::with_capacity(n);

        group.throughput(Throughput::Elements(n as u64));
        group.bench_function(format!("qpp_f32/{n}/ratematch"), |b| {
            b.iter(|| qpp_sched.gather_into(black_box(&src_f32), black_box(&mut out_f32)));
        });
        group.bench_function(format!("qpp_f32/{n}/aff3ct"), |b| {
            b.iter(|| aff_itl.interleave_f32(black_box(&src_f32), black_box(&mut out_f32)));
        });
        group.bench_function(format!("qpp_f32/{n}/pccc"), |b| {
            b.iter(|| {
                pccc_itl
                    .interleave(black_box(&src_f32), black_box(&mut pccc_out))
                    .unwrap();
            });
        });
        group.bench_function(format!("qpp_f32/{n}/comnum_fec_alloc"), |b| {
            b.iter(|| black_box(comnum_qpp.interleave(black_box(&src_f32))));
        });

        let kept = ldpc_kept_indices(n);
        let kept_len = kept.len();
        let keep_sched = Schedule::keep(n, &kept).unwrap();
        let mut aff_punc = Aff3ctPuncturerLdpc::new(kept_len / 2, kept_len, n, &pattern);
        let src_i32 = make_i32(n, 31);
        let mut out_punc_i32 = vec![0i32; kept_len];

        group.throughput(Throughput::Elements(kept_len as u64));
        group.bench_function(format!("ldpc_puncture_i32/{n}/ratematch"), |b| {
            b.iter(|| keep_sched.gather_into(black_box(&src_i32), black_box(&mut out_punc_i32)));
        });
        group.bench_function(format!("ldpc_puncture_i32/{n}/aff3ct"), |b| {
            b.iter(|| {
                aff_punc.puncture_i32(black_box(&src_i32), black_box(&mut out_punc_i32));
            });
        });

        let skip = make_skip_prefix(n);
        let circ_punc = Schedule::circular(n, n / 8, (n * 3) / 4, &skip).unwrap();
        let comnum_sel = ComnumBitSelection::new(
            circ_punc.tx_to_code().iter().map(|&x| x as usize).collect(),
            n,
        )
        .unwrap();
        let mut out_circ_f32 = vec![0.0f32; circ_punc.tx_len()];

        group.throughput(Throughput::Elements(circ_punc.tx_len() as u64));
        group.bench_function(format!("circular_select_f32/{n}/ratematch"), |b| {
            b.iter(|| circ_punc.gather_into(black_box(&src_f32), black_box(&mut out_circ_f32)));
        });
        group.bench_function(format!("circular_select_f32/{n}/comnum_fec_alloc"), |b| {
            b.iter(|| black_box(comnum_sel.select(black_box(&src_f32)).unwrap()));
        });
    }

    group.finish();
}

fn panel3_reverse_transfer(c: &mut Criterion) {
    let mut group = c.benchmark_group("reverse_transfer");
    let pattern = ldpc_puncture_pattern_16();

    for &n in &SIZES {
        let (f1, f2) = lte_qpp_params(n);
        let qpp_sched = interleave::qpp(n, f1, f2).unwrap();
        let comnum_qpp = ComnumInterleaver::qpp(n, f1 as usize, f2 as usize).unwrap();
        let perm_usize: Vec<usize> = qpp_sched.tx_to_code().iter().map(|&x| x as usize).collect();
        let pccc_itl = PcccInterleaver::new(&perm_usize).unwrap();
        let mut aff_itl = Aff3ctInterleaver::new_lte(n, 1);

        let rx_f32 = make_f32(n, 23);
        let mut out_f32 = vec![0.0f32; n];
        let mut pccc_out = Vec::with_capacity(n);

        group.throughput(Throughput::Elements(n as u64));
        group.bench_function(format!("qpp_deinterleave_f32/{n}/ratematch"), |b| {
            b.iter(|| qpp_sched.scatter_into(black_box(&rx_f32), 0.0f32, black_box(&mut out_f32)));
        });
        group.bench_function(format!("qpp_deinterleave_f32/{n}/aff3ct"), |b| {
            b.iter(|| aff_itl.deinterleave_f32(black_box(&rx_f32), black_box(&mut out_f32)));
        });
        group.bench_function(format!("qpp_deinterleave_f32/{n}/pccc"), |b| {
            b.iter(|| {
                pccc_itl
                    .deinterleave(black_box(&rx_f32), black_box(&mut pccc_out))
                    .unwrap();
            });
        });
        group.bench_function(format!("qpp_deinterleave_f32/{n}/comnum_fec_alloc"), |b| {
            b.iter(|| black_box(comnum_qpp.deinterleave(black_box(&rx_f32))));
        });

        let kept = ldpc_kept_indices(n);
        let kept_len = kept.len();
        let keep_sched = Schedule::keep(n, &kept).unwrap();
        let mut aff_punc = Aff3ctPuncturerLdpc::new(kept_len / 2, kept_len, n, &pattern);
        let rx_punc_f32 = make_f32(kept_len, 41);

        group.bench_function(format!("ldpc_depuncture_f32/{n}/ratematch"), |b| {
            b.iter(|| {
                keep_sched.scatter_into(black_box(&rx_punc_f32), 0.0f32, black_box(&mut out_f32));
            });
        });
        group.bench_function(format!("ldpc_depuncture_f32/{n}/aff3ct"), |b| {
            b.iter(|| {
                aff_punc.depuncture_f32(black_box(&rx_punc_f32), black_box(&mut out_f32));
            });
        });

        let skip = make_skip_prefix(n);
        let circ_rep = Schedule::circular(n, n / 8, n * 2, &skip).unwrap();
        let comnum_sel_rep = ComnumBitSelection::new(
            circ_rep.tx_to_code().iter().map(|&x| x as usize).collect(),
            n,
        )
        .unwrap();
        let rx_rep_f64 = make_f64(circ_rep.tx_len(), 59);
        let mut out_f64 = vec![0.0f64; n];

        group.throughput(Throughput::Elements(circ_rep.tx_len() as u64));
        group.bench_function(format!("circular_fold_f64/{n}/ratematch"), |b| {
            b.iter(|| {
                circ_rep.fold_into(
                    black_box(&rx_rep_f64),
                    black_box(&mut out_f64),
                    |_| 0.0f64,
                    |acc, &v| *acc += v,
                );
            });
        });
        group.bench_function(format!("circular_fold_f64/{n}/comnum_fec"), |b| {
            b.iter(|| {
                comnum_sel_rep
                    .accumulate_into(black_box(&rx_rep_f64), black_box(&mut out_f64))
                    .unwrap();
            });
        });
    }

    group.finish();
}

fn panel4_row_gather(c: &mut Criterion) {
    let mut group = c.benchmark_group("row_gather");
    let (f1, f2) = lte_qpp_params(ROW_CODE_LEN);
    let qpp_1024 = interleave::qpp(ROW_CODE_LEN, f1, f2).unwrap();

    for &stride in &ROW_STRIDES {
        let src_rows = make_f32(ROW_CODE_LEN * stride, 101);
        let mut out_rows = vec![0.0f32; ROW_CODE_LEN * stride];
        let mut aff_itl = Aff3ctInterleaver::new_lte(ROW_CODE_LEN, stride);

        group.throughput(Throughput::Elements((ROW_CODE_LEN * stride) as u64));
        group.bench_function(format!("qpp_f32/s{stride}/ratematch"), |b| {
            b.iter(|| {
                qpp_1024.gather_rows_into(black_box(&src_rows), stride, black_box(&mut out_rows));
            });
        });
        group.bench_function(format!("qpp_f32/s{stride}/aff3ct"), |b| {
            b.iter(|| {
                aff_itl.interleave_rows_f32(black_box(&src_rows), black_box(&mut out_rows));
            });
        });
    }

    group.finish();
}

fn verified_criterion() -> Criterion {
    let _ = verify_all();
    Criterion::default()
        .sample_size(20)
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_millis(1500))
}

criterion_group! {
    name = benches;
    config = verified_criterion();
    targets = panel1_construct, panel2_forward_gather, panel3_reverse_transfer, panel4_row_gather
}
criterion_main!(benches);
