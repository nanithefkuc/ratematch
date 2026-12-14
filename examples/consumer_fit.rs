//! Standalone consumer-fit example demonstrating `ratematch` integration
//! patterns for binary LDPC HARQ combining, single-shot stack-local fibre
//! accumulation, Q-ary row accumulation, and 5G-style Polar rate matching.

#![forbid(unsafe_code)]

use ratematch::RateMatchError;
use ratematch::interleave;
use ratematch::schedule::{Coordinate, Schedule, Shortening};

const LLR_MAX: i8 = 63;
const LLR_POS_INF: i8 = 127;
const LLR_NEG_INF: i8 = -127;

#[inline]
fn canonicalize_llr(value: i8) -> i8 {
    if value == LLR_POS_INF || value == LLR_NEG_INF {
        value
    } else {
        value.clamp(-LLR_MAX, LLR_MAX)
    }
}

#[inline]
fn add_sat_llr(lhs: i8, rhs: i8) -> i8 {
    if (lhs == LLR_POS_INF && rhs == LLR_NEG_INF) || (lhs == LLR_NEG_INF && rhs == LLR_POS_INF) {
        0
    } else if lhs == LLR_POS_INF || lhs == LLR_NEG_INF {
        lhs
    } else if rhs == LLR_POS_INF || rhs == LLR_NEG_INF {
        rhs
    } else {
        canonicalize_llr(lhs)
            .saturating_add(canonicalize_llr(rhs))
            .clamp(-LLR_MAX, LLR_MAX)
    }
}

/// Model widened binary LLR evidence accumulator matching `softmetric`'s
/// `MAX = 63` finite bound and sticky `±127` known-bit sentinel contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ModelEvidence {
    finite_sum: i64,
    pos_inf: u64,
    neg_inf: u64,
}

impl ModelEvidence {
    fn new(prior: i8) -> Self {
        let mut acc = Self::default();
        acc.add_llr(prior);
        acc
    }

    fn add_llr(&mut self, value: i8) {
        if value == LLR_POS_INF {
            self.pos_inf += 1;
        } else if value == LLR_NEG_INF {
            self.neg_inf += 1;
        } else {
            self.finite_sum += i64::from(canonicalize_llr(value));
        }
    }

    fn project(self) -> i8 {
        match (self.pos_inf > 0, self.neg_inf > 0) {
            (false, false) => {
                let bound = i64::from(LLR_MAX);
                i8::try_from(self.finite_sum.clamp(-bound, bound)).unwrap_or(0)
            }
            (true, false) => LLR_POS_INF,
            (false, true) => LLR_NEG_INF,
            (true, true) => 0,
        }
    }
}

fn run_binary_ldpc_harq() {
    // Contrast widened evidence against naive saturating pairwise addition:
    // (60, 60, -60) sums to 60 in widened evidence instead of saturating to 3.
    let naive = add_sat_llr(add_sat_llr(60, 60), -60);
    assert_eq!(naive, 3);

    let mut widened = ModelEvidence::new(60);
    widened.add_llr(60);
    widened.add_llr(-60);
    assert_eq!(widened.project(), 60);

    // Sticky sentinels dominate finite observations, cancel oppositely, and
    // noncanonical gap codes (such as `i8::MIN`) clamp to `±63`.
    let mut sentinel = ModelEvidence::new(LLR_POS_INF);
    sentinel.add_llr(-60);
    assert_eq!(sentinel.project(), LLR_POS_INF);
    sentinel.add_llr(LLR_NEG_INF);
    assert_eq!(sentinel.project(), 0);
    assert_eq!(ModelEvidence::new(i8::MIN).project(), -LLR_MAX);

    // Mother code length N = 12 with shortened known-zero prefix [0, 1].
    let n = 12;
    let shortening = Shortening::new(n, &[0, 1]).expect("valid shortening");

    // Round 1 (RV0), Round 2 (Chase retransmission), Round 3 (IR wrap-around).
    let rv0 = Schedule::circular(n, 2, 8, shortening.indices()).expect("rv0");
    let rv0_chase = Schedule::circular(n, 2, 8, shortening.indices()).expect("chase");
    let rv1_ir = Schedule::circular(n, 8, 8, shortening.indices()).expect("ir");

    let bound0 = shortening.bind(&rv0).expect("rv0 omits shortened prefix");
    assert_eq!(bound0.shortened_count(), 2);
    assert_eq!(bound0.punctured_count(), 2);
    assert_eq!(bound0.classify(0), Coordinate::Shortened);
    assert_eq!(bound0.classify(2), Coordinate::Transmitted);
    assert_eq!(bound0.classify(10), Coordinate::Punctured);

    let bound1 = shortening
        .bind(&rv1_ir)
        .expect("rv1 omits shortened prefix");
    assert_eq!(bound1.shortened_count(), 2);
    assert_eq!(bound1.punctured_count(), 2);

    // Attempting to bind a circular schedule that did not skip shortened indices fails cleanly.
    let unskipped = Schedule::circular(n, 0, 8, &[]).expect("unskipped schedule");
    assert_eq!(
        shortening.bind(&unskipped),
        Err(RateMatchError::ShortenedTransmitted { index: 0 })
    );

    // Transmit-side gather over mother codeword (shortened indices fixed to 0).
    let codeword = [0u8, 0, 1, 0, 1, 1, 0, 0, 1, 0, 1, 1];
    let mut tx0 = [0u8; 8];
    let mut tx1 = [0u8; 8];
    rv0.gather_into(&codeword, &mut tx0);
    rv1_ir.gather_into(&codeword, &mut tx1);
    assert_eq!(tx0, [1, 0, 1, 1, 0, 0, 1, 0]);
    assert_eq!(tx1, [1, 0, 1, 1, 1, 0, 1, 1]);

    // Receive-side multi-round HARQ accumulation into persistent mother buffer.
    let rx_rv0 = [60i8, 12, -20, -15, 10, 8, -30, 14];
    let rx_chase = [60i8, 15, -18, -12, 9, 11, -25, 10];
    let rx_ir = [-28i8, 16, -22, -19, -60, 14, -20, -16];

    let mut acc = [ModelEvidence::default(); 12];
    rv0.fold_into(
        &rx_rv0,
        &mut acc,
        |i| {
            if shortening.contains(i) {
                ModelEvidence::new(LLR_POS_INF)
            } else {
                ModelEvidence::default()
            }
        },
        |slot, &llr| slot.add_llr(llr),
    );
    rv0_chase.accumulate_assign(&rx_chase, &mut acc, |slot, &llr| slot.add_llr(llr));
    rv1_ir.accumulate_assign(&rx_ir, &mut acc, |slot, &llr| slot.add_llr(llr));

    let mut posterior = [0i8; 12];
    for (dst, ev) in posterior.iter_mut().zip(acc) {
        *dst = ev.project();
    }
    assert_eq!(
        posterior,
        [127, 127, 60, 41, -58, -43, 19, 19, -63, 40, -22, -19]
    );
}

fn run_single_shot_fibre_accumulation() {
    // Single-shot repetition combining with zero O(N) widened state buffer:
    // accumulate each mother coordinate in a stack-local scalar via `fibre(i)`.
    let n = 6;
    let shortening = Shortening::new(n, &[0]).expect("valid shortening");
    let sched = Schedule::circular(n, 2, 12, shortening.indices()).expect("circular repetition");
    let _bound = shortening.bind(&sched).expect("disjoint shortening");

    let rx = [60i8, 25, -12, 18, 30, 60, 22, -14, 15, -10, -60, 20];
    let mut mother_llr = [0i8; 6];

    for (i, slot) in mother_llr.iter_mut().enumerate() {
        let mut local = if shortening.contains(i) {
            ModelEvidence::new(LLR_POS_INF)
        } else {
            ModelEvidence::default()
        };
        for &tx_pos in sched.fibre(i) {
            local.add_llr(rx[tx_pos as usize]);
        }
        *slot = local.project();
    }

    assert_eq!(mother_llr, [127, 20, 60, 63, -26, 33]);

    // Verify exact parity with an O(N) widened `fold_into` pass.
    let mut ref_acc = [ModelEvidence::default(); 6];
    sched.fold_into(
        &rx,
        &mut ref_acc,
        |i| {
            if shortening.contains(i) {
                ModelEvidence::new(LLR_POS_INF)
            } else {
                ModelEvidence::default()
            }
        },
        |slot, &llr| slot.add_llr(llr),
    );
    for (got, ev) in mother_llr.iter().zip(ref_acc) {
        assert_eq!(*got, ev.project());
    }
}

#[allow(clippy::cast_possible_truncation)]
fn project_qary_row(acc_row: &[f64], out_row: &mut [f32]) {
    let mut max_val = f64::NEG_INFINITY;
    for &v in acc_row {
        if v > max_val {
            max_val = v;
        }
    }
    if max_val == f64::NEG_INFINITY {
        out_row.fill(0.0);
        return;
    }
    for (&v, dst) in acc_row.iter().zip(out_row.iter_mut()) {
        if v == f64::NEG_INFINITY {
            *dst = f32::NEG_INFINITY;
        } else {
            let diff = (v - max_val) as f32;
            if diff == 0.0 {
                *dst = 0.0;
            } else if diff == f32::NEG_INFINITY {
                *dst = -f32::MAX;
            } else {
                *dst = diff;
            }
        }
    }
}

fn run_qary_row_accumulation() {
    const Q: usize = 4;
    const N: usize = 6;

    let shortening = Shortening::new(N, &[0]).expect("valid shortening");
    let r1 = Schedule::circular(N, 1, 3, &[0, 5]).expect("r1");
    let r2 = Schedule::circular(N, 2, 4, &[0, 5]).expect("r2");
    let b1 = shortening.bind(&r1).expect("r1 omits shortened coord");
    let b2 = shortening.bind(&r2).expect("r2 omits shortened coord");
    assert_eq!(b1.punctured_count(), 2);
    assert_eq!(b2.punctured_count(), 1);

    let mut acc = [0.0f64; N * Q];
    // Shortened coordinate 0 is known symbol 0.
    acc[..Q].copy_from_slice(&[0.0, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]);

    // Round 1: coordinates [1, 2, 3]. Symbol 3 at coordinate 1 is impossible (-inf).
    let rx1: [f32; 3 * Q] = [
        0.0,
        -1.0,
        -2.0,
        f32::NEG_INFINITY, // coord 1
        -1.5,
        0.0,
        -3.0,
        -4.0, // coord 2
        0.0,
        -0.5,
        -1.0,
        -2.0, // coord 3
    ];
    // Round 2: coordinates [2, 3, 4, 1]. Coordinate 5 remains punctured across both rounds.
    let rx2: [f32; 4 * Q] = [
        -0.5, 0.0, -1.0, -2.0, // coord 2
        0.0, -1.5, -2.0, -3.0, // coord 3
        -3.0, -1.0, 0.0, -2.0, // coord 4
        -0.5, 0.0, -1.5, -0.25, // coord 1
    ];

    let update_row = |dst: &mut [f64], src: &[f32]| {
        for (d, &s) in dst.iter_mut().zip(src) {
            if s == f32::NEG_INFINITY || *d == f64::NEG_INFINITY {
                *d = f64::NEG_INFINITY;
            } else {
                *d += f64::from(s);
            }
        }
    };

    r1.accumulate_rows_assign(&rx1, Q, &mut acc, update_row);
    r2.accumulate_rows_assign(&rx2, Q, &mut acc, update_row);

    let mut normalized = [0.0f32; N * Q];
    for (acc_row, out_row) in acc
        .as_chunks::<Q>()
        .0
        .iter()
        .zip(normalized.as_chunks_mut::<Q>().0.iter_mut())
    {
        project_qary_row(acc_row, out_row);
    }

    // Row 0 (shortened known symbol 0).
    assert_eq!(normalized[0].to_bits(), 0.0f32.to_bits());
    let row0_rest_neg_inf = normalized[1..4]
        .iter()
        .all(|v| v.to_bits() == f32::NEG_INFINITY.to_bits());
    assert!(row0_rest_neg_inf);
    // Row 1 (accumulated [-0.5, -1.0, -3.5, -inf], normalized to [0.0, -0.5, -3.0, -inf]).
    assert_eq!(normalized[4].to_bits(), 0.0f32.to_bits());
    assert!((normalized[5] - (-0.5)).abs() < 1.0e-6);
    assert!((normalized[6] - (-3.0)).abs() < 1.0e-6);
    assert_eq!(normalized[7].to_bits(), f32::NEG_INFINITY.to_bits());
    // Row 2 (peak at symbol 1).
    assert_eq!(normalized[9].to_bits(), 0.0f32.to_bits());
    assert!((normalized[8] - (-2.0)).abs() < 1.0e-6);
    // Row 5 (punctured across both rounds -> remains uniform 0.0).
    for &v in &normalized[5 * Q..6 * Q] {
        assert_eq!(v.to_bits(), 0.0f32.to_bits());
    }

    // Forward gather_rows_into and injective scatter_rows_into round-trip on r1.
    let mut gathered = [0.0f32; 3 * Q];
    r1.gather_rows_into(&normalized, Q, &mut gathered);
    let mut scattered = [0.0f32; N * Q];
    r1.scatter_rows_into(&gathered, Q, &[0.0; Q], &mut scattered);
    let r1_rows_match = scattered[Q..4 * Q]
        .iter()
        .zip(&normalized[Q..4 * Q])
        .all(|(a, b)| a.to_bits() == b.to_bits());
    assert!(r1_rows_match);
}

fn run_polar_rate_matching() {
    let n = 16;
    let e = 9;

    let blocks = interleave::subblocks(n, &[0, 1, 2, 4, 3, 5, 6, 7]).expect("subblocks");
    let tri = interleave::triangular(e).expect("triangular");

    // 1. Shortening regime: circular selection keeps prefix `0..e` and omits
    //    suffix `e..n`. Translate omitted interleaved suffix positions back to
    //    mother coordinates via `blocks.tx_to_code()[e..]`.
    let rm_short = Schedule::circular(n, 0, e, &[]).expect("shortening prefix");
    let pipe_short = blocks
        .then(&rm_short)
        .expect("subblocks -> circular")
        .then(&tri)
        .expect("circular -> triangular");

    let omitted_suffix = &blocks.tx_to_code()[e..];
    assert_eq!(omitted_suffix, &[7, 10, 11, 12, 13, 14, 15]);
    let polar_short = Shortening::new(n, omitted_suffix).expect("shortening set");
    let bound_short = polar_short.bind(&pipe_short).expect("disjoint shortening");
    assert_eq!(bound_short.shortened_count(), n - e);
    assert_eq!(bound_short.punctured_count(), 0);
    assert_eq!(bound_short.classify(7), Coordinate::Shortened);
    assert_eq!(bound_short.classify(8), Coordinate::Transmitted);
    assert_eq!(bound_short.classify(9), Coordinate::Transmitted);
    assert_eq!(bound_short.classify(10), Coordinate::Shortened);

    let mother_bits = [1u8, 0, 1, 1, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];
    let mut ch_tx = [0u8; 9];
    pipe_short.gather_into(&mother_bits, &mut ch_tx);
    assert_eq!(ch_tx, [1, 0, 0, 0, 1, 0, 1, 1, 1]);

    // Reverse scatter populates shortened mother coordinates with sticky +INFINITY.
    let rx_short_llr = [-10i8, 12, 8, -5, 7, -9, 14, -6, 11];
    let mut mother_short_llr = [0i8; 16];
    pipe_short.scatter_into(&rx_short_llr, LLR_POS_INF, &mut mother_short_llr);
    for &s in omitted_suffix {
        assert_eq!(mother_short_llr[s as usize], LLR_POS_INF);
    }
    assert_eq!(mother_short_llr[8], -6);
    assert_eq!(mother_short_llr[9], 8);

    // 2. Puncturing regime: circular selection takes suffix `(n - e)..n`,
    //    puncturing interleaved prefix `0..(n - e)`.
    let rm_punc = Schedule::circular(n, n - e, e, &[]).expect("puncturing suffix");
    let pipe_punc = blocks
        .then(&rm_punc)
        .expect("subblocks -> circular")
        .then(&tri)
        .expect("circular -> triangular");

    let no_short = Shortening::new(n, &[]).expect("empty shortening");
    let bound_punc = no_short.bind(&pipe_punc).expect("valid puncturing binding");
    assert_eq!(bound_punc.shortened_count(), 0);
    assert_eq!(bound_punc.punctured_count(), n - e);
    for &p in &blocks.tx_to_code()[..n - e] {
        assert_eq!(bound_punc.classify(p as usize), Coordinate::Punctured);
    }

    let mut mother_punc_llr = [0i8; 16];
    pipe_punc.scatter_into(&rx_short_llr, 0, &mut mother_punc_llr);
    for &p in &blocks.tx_to_code()[..n - e] {
        assert_eq!(mother_punc_llr[p as usize], 0);
    }
}

fn main() {
    run_binary_ldpc_harq();
    run_single_shot_fibre_accumulation();
    run_qary_row_accumulation();
    run_polar_rate_matching();
}
