//! Error variants, constructor validation precedence, 32/64-bit geometry
//! boundaries, and `E3` panic/non-mutation contracts.

use core::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ratematch::RateMatchError;
use ratematch::interleave::{self, Padding};
use ratematch::schedule::{Schedule, Shortening};

#[cfg(target_pointer_width = "64")]
const fn oversized_schedule_len() -> usize {
    (u32::MAX as usize) + 1
}

#[cfg(target_pointer_width = "32")]
const fn oversized_schedule_len() -> usize {
    (isize::MAX as usize) / core::mem::size_of::<u32>()
}

#[test]
fn all_rate_match_error_variants_and_display() {
    let overflow = Schedule::identity(usize::MAX).unwrap_err();
    assert!(matches!(overflow, RateMatchError::GeometryOverflow { .. }));

    let out_of_range = Schedule::from_indices(3, &[1, 5, 4]).unwrap_err();
    assert_eq!(
        out_of_range,
        RateMatchError::IndexOutOfRange {
            position: 1,
            index: 5,
            bound: 3,
        }
    );

    let duplicate = Schedule::keep(3, &[1, 1, 9]).unwrap_err();
    assert_eq!(duplicate, RateMatchError::DuplicateIndex { index: 1 });

    let not_perm = Schedule::permutation(&[1, 1, 3]).unwrap_err();
    assert_eq!(not_perm, RateMatchError::NotPermutation { index: 1 });

    let zero_cols = interleave::rectangular(usize::MAX, 0, Padding::Trailing).unwrap_err();
    assert_eq!(zero_cols, RateMatchError::ZeroColumns);

    let uneven = interleave::subblocks(5, &[0, 1]).unwrap_err();
    assert_eq!(
        uneven,
        RateMatchError::UnevenSubblocks { len: 5, blocks: 2 }
    );

    let invalid_start = Schedule::circular(0, 1, 0, &[]).unwrap_err();
    assert_eq!(
        invalid_start,
        RateMatchError::InvalidStart { start: 1, len: 0 }
    );

    let no_eligible = Schedule::circular(0, 0, 1, &[]).unwrap_err();
    assert_eq!(no_eligible, RateMatchError::NoEligibleCoordinate);

    let sched3 = Schedule::identity(3).unwrap();
    #[allow(clippy::reversed_empty_ranges)]
    let invalid_window = sched3.window(3..1).unwrap_err();
    assert_eq!(
        invalid_window,
        RateMatchError::InvalidWindow {
            start: 3,
            end: 1,
            len: 3,
        }
    );
    assert_eq!(
        sched3.window(0..4),
        Err(RateMatchError::InvalidWindow {
            start: 0,
            end: 4,
            len: 3,
        })
    );

    let not_pow2 = interleave::bit_reversal(0).unwrap_err();
    assert_eq!(not_pow2, RateMatchError::NotPowerOfTwo { len: 0 });
    assert_eq!(
        interleave::bit_reversal(3),
        Err(RateMatchError::NotPowerOfTwo { len: 3 })
    );

    let sched4 = Schedule::identity(4).unwrap();
    let len_mismatch = sched3.then(&sched4).unwrap_err();
    assert_eq!(
        len_mismatch,
        RateMatchError::LengthMismatch {
            expected: 3,
            got: 4,
        }
    );

    let not_bij = Schedule::from_indices(2, &[0, 0])
        .unwrap()
        .inverse()
        .unwrap_err();
    assert_eq!(not_bij, RateMatchError::NotBijective);
    assert_eq!(
        Schedule::keep(3, &[0, 2]).unwrap().inverse(),
        Err(RateMatchError::NotBijective)
    );

    let repeated = Schedule::from_indices(6, &[4, 1, 4]).unwrap();
    let shortened_tx = Shortening::new(6, &[4, 1])
        .unwrap()
        .bind(&repeated)
        .unwrap_err();
    assert_eq!(
        shortened_tx,
        RateMatchError::ShortenedTransmitted { index: 1 }
    );

    // ReserveFailed is triggered through real constructors in `tests/oom.rs`;
    // construct one directly here to verify Display + `core::error::Error` over
    // all 14 variants in one pass.
    let reserve_failed = RateMatchError::ReserveFailed { bytes: 128 };

    let all_variants = [
        (overflow, "geometry overflow"),
        (reserve_failed, "failed to reserve 128 bytes"),
        (out_of_range, "out of range"),
        (duplicate, "duplicate coordinate index 1"),
        (not_perm, "not a permutation"),
        (zero_cols, "nonzero"),
        (uneven, "not divisible"),
        (invalid_start, "invalid circular start"),
        (no_eligible, "no eligible coordinates"),
        (invalid_window, "invalid window"),
        (not_pow2, "power of two"),
        (len_mismatch, "domain length mismatch"),
        (not_bij, "not bijective"),
        (shortened_tx, "shortened mother coordinate 1 is transmitted"),
    ];

    for (err, expected_substr) in &all_variants {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.contains(expected_substr),
            "Display '{msg}' missing '{expected_substr}'"
        );
        let dyn_err: &dyn Error = err;
        assert!(dyn_err.source().is_none());
    }
}

#[test]
fn m5_constructor_precedence_matrix() {
    let oversized = oversized_schedule_len();

    // Circular precedence: geometry -> start -> skip (left-to-right) -> len == 0 -> eligible.
    assert_eq!(
        Schedule::circular(0, 1, 0, &[]),
        Err(RateMatchError::InvalidStart { start: 1, len: 0 })
    );
    assert_eq!(
        Schedule::circular(0, 1, 1, &[9]),
        Err(RateMatchError::InvalidStart { start: 1, len: 0 })
    );
    assert_eq!(
        Schedule::circular(4, 4, 1, &[9]),
        Err(RateMatchError::InvalidStart { start: 4, len: 4 })
    );
    assert_eq!(
        Schedule::circular(0, 0, 1, &[0]),
        Err(RateMatchError::IndexOutOfRange {
            position: 0,
            index: 0,
            bound: 0,
        })
    );
    assert_eq!(
        Schedule::circular(0, 0, 1, &[]),
        Err(RateMatchError::NoEligibleCoordinate)
    );
    assert_eq!(
        Schedule::circular(3, 0, 1, &[0, 1, 2]),
        Err(RateMatchError::NoEligibleCoordinate)
    );
    assert_eq!(
        Schedule::circular(3, 0, 0, &[1, 1]),
        Err(RateMatchError::DuplicateIndex { index: 1 })
    );
    assert_eq!(
        Schedule::circular(3, 0, 1, &[0, 0, 9]),
        Err(RateMatchError::DuplicateIndex { index: 0 })
    );
    assert_eq!(
        Schedule::circular(3, 0, 1, &[0, 9, 0]),
        Err(RateMatchError::IndexOutOfRange {
            position: 1,
            index: 9,
            bound: 3,
        })
    );
    let circ_empty = Schedule::circular(3, 0, 0, &[0, 1, 2]).unwrap();
    assert_eq!(circ_empty.code_len(), 3);
    assert_eq!(circ_empty.tx_len(), 0);

    // Repeat precedence: n geometry -> checked_mul -> tx_len == 0 -> reserve.
    assert!(matches!(
        Schedule::repeat(oversized, 0),
        Err(RateMatchError::GeometryOverflow { .. })
    ));
    assert!(matches!(
        Schedule::repeat(usize::MAX, 0),
        Err(RateMatchError::GeometryOverflow {
            count: usize::MAX,
            factor: 1,
        })
    ));
    let rep_empty = Schedule::repeat(0, usize::MAX).unwrap();
    assert_eq!(rep_empty.code_len(), 0);
    assert_eq!(rep_empty.tx_len(), 0);
    assert!(rep_empty.tx_to_code().is_empty());

    // Rectangular precedence: ZeroColumns -> GeometryOverflow.
    assert_eq!(
        interleave::rectangular(oversized, 0, Padding::Trailing),
        Err(RateMatchError::ZeroColumns)
    );
    assert_eq!(
        interleave::rectangular(oversized, 0, Padding::Leading),
        Err(RateMatchError::ZeroColumns)
    );
    assert!(matches!(
        interleave::rectangular(oversized, 3, Padding::Trailing),
        Err(RateMatchError::GeometryOverflow { .. })
    ));

    // Bit-reversal precedence: NotPowerOfTwo -> GeometryOverflow.
    assert_eq!(
        interleave::bit_reversal(0),
        Err(RateMatchError::NotPowerOfTwo { len: 0 })
    );
    assert_eq!(
        interleave::bit_reversal(6),
        Err(RateMatchError::NotPowerOfTwo { len: 6 })
    );

    // Subblocks precedence: ZeroColumns -> GeometryOverflow -> permutation -> UnevenSubblocks.
    assert_eq!(
        interleave::subblocks(oversized, &[]),
        Err(RateMatchError::ZeroColumns)
    );
    assert!(matches!(
        interleave::subblocks(oversized, &[0]),
        Err(RateMatchError::GeometryOverflow { .. })
    ));
    assert_eq!(
        interleave::subblocks(5, &[0, 0]),
        Err(RateMatchError::NotPermutation { index: 0 })
    );
    assert_eq!(
        interleave::subblocks(5, &[0, 2]),
        Err(RateMatchError::IndexOutOfRange {
            position: 1,
            index: 2,
            bound: 2,
        })
    );
    assert_eq!(
        interleave::subblocks(5, &[0, 1]),
        Err(RateMatchError::UnevenSubblocks { len: 5, blocks: 2 })
    );
    assert_eq!(
        interleave::subblocks(0, &[1, 1]),
        Err(RateMatchError::NotPermutation { index: 1 })
    );

    // Left-to-right validation in keep / drop / Shortening::new / permutation.
    assert_eq!(
        Schedule::keep(3, &[1, 1, 9]),
        Err(RateMatchError::DuplicateIndex { index: 1 })
    );
    assert_eq!(
        Schedule::keep(3, &[1, 9, 1]),
        Err(RateMatchError::IndexOutOfRange {
            position: 1,
            index: 9,
            bound: 3,
        })
    );
    assert_eq!(
        Schedule::drop(3, &[1, 1, 9]),
        Err(RateMatchError::DuplicateIndex { index: 1 })
    );
    assert_eq!(
        Schedule::drop(3, &[1, 9, 1]),
        Err(RateMatchError::IndexOutOfRange {
            position: 1,
            index: 9,
            bound: 3,
        })
    );
    assert_eq!(
        Shortening::new(3, &[1, 1, 9]),
        Err(RateMatchError::DuplicateIndex { index: 1 })
    );
    assert_eq!(
        Shortening::new(3, &[1, 9, 1]),
        Err(RateMatchError::IndexOutOfRange {
            position: 1,
            index: 9,
            bound: 3,
        })
    );
    assert_eq!(
        Schedule::permutation(&[1, 3, 1]),
        Err(RateMatchError::IndexOutOfRange {
            position: 1,
            index: 3,
            bound: 3,
        })
    );
    assert_eq!(
        Schedule::permutation(&[1, 1, 3]),
        Err(RateMatchError::NotPermutation { index: 1 })
    );

    // Permuted-columns precedence: ZeroColumns -> GeometryOverflow -> column permutation.
    assert_eq!(
        interleave::permuted_columns(usize::MAX, &[], Padding::Trailing),
        Err(RateMatchError::ZeroColumns)
    );
    assert_eq!(
        interleave::permuted_columns(oversized, &[], Padding::Leading),
        Err(RateMatchError::ZeroColumns)
    );
    assert!(matches!(
        interleave::permuted_columns(oversized, &[0], Padding::Trailing),
        Err(RateMatchError::GeometryOverflow { .. })
    ));
    assert_eq!(
        interleave::permuted_columns(0, &[1, 1], Padding::Leading),
        Err(RateMatchError::NotPermutation { index: 1 })
    );
    assert_eq!(
        interleave::permuted_columns(0, &[2, 0], Padding::Trailing),
        Err(RateMatchError::IndexOutOfRange {
            position: 0,
            index: 2,
            bound: 2,
        })
    );

    // Binding length mismatch precedes shortening overlap check.
    let s5 = Schedule::identity(5).unwrap();
    let sh4 = Shortening::new(4, &[0]).unwrap();
    assert_eq!(
        sh4.bind(&s5),
        Err(RateMatchError::LengthMismatch {
            expected: 4,
            got: 5,
        })
    );
}

#[cfg(target_pointer_width = "64")]
#[test]
fn geometry_boundaries_64bit() {
    let over = (u32::MAX as usize) + 1;
    let expected = Err(RateMatchError::GeometryOverflow {
        count: over,
        factor: 1,
    });

    assert_eq!(Schedule::identity(over), expected);
    assert_eq!(Schedule::from_indices(over, &[]), expected);
    assert_eq!(Schedule::keep(over, &[]), expected);
    assert_eq!(Schedule::drop(over, &[]), expected);
    assert_eq!(Schedule::repeat(over, 0), expected);
    assert_eq!(Schedule::repeat(2, (u32::MAX as usize) / 2 + 1), expected);
    assert_eq!(Schedule::circular(over, 0, 0, &[]), expected);
    assert_eq!(Schedule::circular(4, 0, over, &[]), expected);
    assert_eq!(
        Shortening::new(over, &[]),
        Err(RateMatchError::GeometryOverflow {
            count: over,
            factor: 1,
        })
    );
    assert_eq!(interleave::rectangular(over, 3, Padding::Leading), expected);
    assert_eq!(
        interleave::permuted_columns(over, &[0], Padding::Trailing),
        expected
    );
    assert_eq!(interleave::subblocks(over, &[0]), expected);
    assert_eq!(interleave::triangular(over), expected);
    assert_eq!(interleave::qpp(over, 1, 0), expected);
    assert_eq!(
        interleave::bit_reversal((1usize << 32) + 1),
        Err(RateMatchError::NotPowerOfTwo {
            len: (1usize << 32) + 1,
        })
    );
    assert_eq!(
        interleave::bit_reversal(1usize << 32),
        Err(RateMatchError::GeometryOverflow {
            count: 1usize << 32,
            factor: 1,
        })
    );
}

#[cfg(target_pointer_width = "32")]
#[test]
fn geometry_boundaries_32bit() {
    let max_m = (isize::MAX as usize) / core::mem::size_of::<u32>();
    let over = max_m;
    let expected = Err(RateMatchError::GeometryOverflow {
        count: max_m + 1,
        factor: core::mem::size_of::<u32>(),
    });

    assert_eq!(Schedule::identity(over), expected);
    assert_eq!(Schedule::from_indices(over, &[]), expected);
    assert_eq!(Schedule::keep(over, &[]), expected);
    assert_eq!(Schedule::drop(over, &[]), expected);
    assert_eq!(Schedule::repeat(over, 0), expected);
    assert_eq!(Schedule::repeat(2, (max_m / 2) + 1), expected);
    assert_eq!(Schedule::circular(over, 0, 0, &[]), expected);
    assert_eq!(Schedule::circular(4, 0, max_m + 1, &[]), expected);
    assert_eq!(interleave::rectangular(over, 3, Padding::Leading), expected);
    assert_eq!(
        interleave::permuted_columns(over, &[0], Padding::Trailing),
        expected
    );
    assert_eq!(interleave::subblocks(over, &[0]), expected);
    assert_eq!(interleave::triangular(over), expected);
    assert_eq!(interleave::qpp(over, 1, 0), expected);
    assert_eq!(
        interleave::bit_reversal((1usize << 30) + 1),
        Err(RateMatchError::NotPowerOfTwo {
            len: (1usize << 30) + 1,
        })
    );
    assert_eq!(
        interleave::bit_reversal(1usize << 31),
        Err(RateMatchError::GeometryOverflow {
            count: (1usize << 31) + 1,
            factor: core::mem::size_of::<u32>(),
        })
    );
}

// --- E3 panic contracts ---

#[test]
#[should_panic(expected = "Schedule::gather_into: source length 2 does not match code_len 3")]
fn e3_gather_into_source_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 2];
    s.gather_into(&[1, 2], &mut out);
}

#[test]
#[should_panic(expected = "Schedule::gather_into: out length 3 does not match tx_len 2")]
fn e3_gather_into_out_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 3];
    s.gather_into(&[1, 2, 3], &mut out);
}

#[test]
#[should_panic(expected = "Schedule::gather_rows_into: stride must be nonzero (got 0)")]
fn e3_gather_rows_into_zero_stride() {
    let s = Schedule::identity(2).unwrap();
    let mut out = [0i32; 0];
    s.gather_rows_into(&[0i32; 0], 0, &mut out);
}

#[test]
#[should_panic(expected = "Schedule::gather_rows_into: code_len 2 * stride")]
fn e3_gather_rows_into_stride_overflow() {
    let s = Schedule::identity(2).unwrap();
    let mut out = [0i32; 0];
    s.gather_rows_into(&[0i32; 0], usize::MAX, &mut out);
}

#[test]
#[should_panic(
    expected = "Schedule::gather_rows_into: source length 4 does not match code_len 3 * stride 2 (6)"
)]
fn e3_gather_rows_into_source_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 4];
    s.gather_rows_into(&[1, 2, 3, 4], 2, &mut out);
}

#[test]
#[should_panic(
    expected = "Schedule::gather_rows_into: out length 2 does not match tx_len 2 * stride 2 (4)"
)]
fn e3_gather_rows_into_out_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 2];
    s.gather_rows_into(&[1, 2, 3, 4, 5, 6], 2, &mut out);
}

#[test]
#[should_panic(
    expected = "Schedule::scatter_into: schedule must be injective (max_multiplicity is 2)"
)]
fn e3_scatter_into_non_injective() {
    let s = Schedule::from_indices(2, &[0, 0]).unwrap();
    let mut out = [0i32; 2];
    s.scatter_into(&[1, 2], 0, &mut out);
}

#[test]
#[should_panic(expected = "Schedule::scatter_into: source length 1 does not match tx_len 2")]
fn e3_scatter_into_source_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 3];
    s.scatter_into(&[1], 0, &mut out);
}

#[test]
#[should_panic(expected = "Schedule::scatter_into: out length 2 does not match code_len 3")]
fn e3_scatter_into_out_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 2];
    s.scatter_into(&[1, 2], 0, &mut out);
}

#[test]
#[should_panic(
    expected = "Schedule::scatter_rows_into: schedule must be injective (max_multiplicity is 2)"
)]
fn e3_scatter_rows_into_non_injective() {
    let s = Schedule::from_indices(2, &[1, 1]).unwrap();
    let mut out = [0i32; 4];
    s.scatter_rows_into(&[1, 2, 3, 4], 2, &[0, 0], &mut out);
}

#[test]
#[should_panic(expected = "Schedule::scatter_rows_into: stride must be nonzero (got 0)")]
fn e3_scatter_rows_into_zero_stride() {
    let s = Schedule::identity(2).unwrap();
    let mut out = [0i32; 0];
    s.scatter_rows_into(&[0i32; 0], 0, &[0i32; 0], &mut out);
}

#[test]
#[should_panic(expected = "Schedule::scatter_rows_into: fill length 1 does not match stride 2")]
fn e3_scatter_rows_into_bad_fill_even_on_bijection() {
    let s = Schedule::identity(2).unwrap();
    let mut out = [0i32; 4];
    s.scatter_rows_into(&[1, 2, 3, 4], 2, &[0], &mut out);
}

#[test]
#[should_panic(expected = "Schedule::scatter_rows_into: tx_len 2 * stride")]
fn e3_scatter_rows_into_stride_overflow() {
    let s = Schedule::identity(2).unwrap();
    let mut out = [0i32; 0];
    s.scatter_rows_into(&[0i32; 0], usize::MAX, &[0i32; 0], &mut out);
}

#[test]
#[should_panic(
    expected = "Schedule::scatter_rows_into: source length 2 does not match tx_len 2 * stride 2 (4)"
)]
fn e3_scatter_rows_into_source_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 6];
    s.scatter_rows_into(&[1, 2], 2, &[9, 9], &mut out);
}

#[test]
#[should_panic(
    expected = "Schedule::scatter_rows_into: out length 4 does not match code_len 3 * stride 2 (6)"
)]
fn e3_scatter_rows_into_out_mismatch() {
    let s = Schedule::keep(3, &[0, 2]).unwrap();
    let mut out = [0i32; 4];
    s.scatter_rows_into(&[1, 2, 3, 4], 2, &[9, 9], &mut out);
}

#[test]
#[should_panic(expected = "Schedule::fold_into: source length 2 does not match tx_len 3")]
fn e3_fold_into_source_mismatch() {
    let s = Schedule::from_indices(2, &[0, 1, 0]).unwrap();
    let mut out = [0i32; 2];
    s.fold_into(&[1, 2], &mut out, |_| 0, |acc, &x| *acc += x);
}

#[test]
#[should_panic(expected = "Schedule::fold_into: out length 1 does not match code_len 2")]
fn e3_fold_into_out_mismatch() {
    let s = Schedule::from_indices(2, &[0, 1, 0]).unwrap();
    let mut out = [0i32; 1];
    s.fold_into(&[1, 2, 3], &mut out, |_| 0, |acc, &x| *acc += x);
}

#[test]
#[should_panic(expected = "Schedule::accumulate_assign: source length 2 does not match tx_len 3")]
fn e3_accumulate_assign_source_mismatch() {
    let s = Schedule::from_indices(2, &[0, 1, 0]).unwrap();
    let mut acc = [0i32; 2];
    s.accumulate_assign(&[1, 2], &mut acc, |slot, &x| *slot += x);
}

#[test]
#[should_panic(expected = "Schedule::accumulate_assign: acc length 1 does not match code_len 2")]
fn e3_accumulate_assign_acc_mismatch() {
    let s = Schedule::from_indices(2, &[0, 1, 0]).unwrap();
    let mut acc = [0i32; 1];
    s.accumulate_assign(&[1, 2, 3], &mut acc, |slot, &x| *slot += x);
}

#[test]
#[should_panic(expected = "Schedule::accumulate_rows_assign: stride must be nonzero (got 0)")]
fn e3_accumulate_rows_assign_zero_stride() {
    let s = Schedule::identity(2).unwrap();
    let mut acc = [0i32; 0];
    s.accumulate_rows_assign(&[0i32; 0], 0, &mut acc, |_, _| {});
}

#[test]
#[should_panic(expected = "Schedule::accumulate_rows_assign: tx_len 2 * stride")]
fn e3_accumulate_rows_assign_stride_overflow() {
    let s = Schedule::identity(2).unwrap();
    let mut acc = [0i32; 0];
    s.accumulate_rows_assign(&[0i32; 0], usize::MAX, &mut acc, |_, _| {});
}

#[test]
#[should_panic(
    expected = "Schedule::accumulate_rows_assign: source length 4 does not match tx_len 3 * stride 2 (6)"
)]
fn e3_accumulate_rows_assign_source_mismatch() {
    let s = Schedule::from_indices(2, &[0, 1, 0]).unwrap();
    let mut acc = [0i32; 4];
    s.accumulate_rows_assign(&[1, 2, 3, 4], 2, &mut acc, |_, _| {});
}

#[test]
#[should_panic(
    expected = "Schedule::accumulate_rows_assign: acc length 2 does not match code_len 2 * stride 2 (4)"
)]
fn e3_accumulate_rows_assign_acc_mismatch() {
    let s = Schedule::from_indices(2, &[0, 1, 0]).unwrap();
    let mut acc = [0i32; 2];
    s.accumulate_rows_assign(&[1, 2, 3, 4, 5, 6], 2, &mut acc, |_, _| {});
}

#[test]
#[should_panic(expected = "Schedule::fibre: code coordinate 3 out of range for code_len 3")]
fn e3_fibre_out_of_range() {
    let s = Schedule::identity(3).unwrap();
    let _ = s.fibre(3);
}

#[test]
#[should_panic(expected = "Schedule::multiplicity: code coordinate 0 out of range for code_len 0")]
fn e3_multiplicity_out_of_range() {
    let s = Schedule::identity(0).unwrap();
    let _ = s.multiplicity(0);
}

#[test]
#[should_panic(expected = "Shortening::contains: code coordinate 4 out of range for code_len 4")]
fn e3_shortening_contains_out_of_range() {
    let sh = Shortening::new(4, &[1]).unwrap();
    let _ = sh.contains(4);
}

#[test]
#[should_panic(expected = "BoundSchedule::classify: code coordinate 4 out of range for code_len 4")]
fn e3_bound_classify_out_of_range() {
    let s = Schedule::drop(4, &[1]).unwrap();
    let sh = Shortening::new(4, &[1]).unwrap();
    let bound = sh.bind(&s).unwrap();
    let _ = bound.classify(4);
}

#[test]
fn failed_transfer_preconditions_leave_buffers_and_closures_untouched() {
    let non_inj = Schedule::from_indices(3, &[2, 0, 2]).unwrap();
    let inj = Schedule::keep(3, &[0, 2]).unwrap();
    let bij = Schedule::identity(2).unwrap();

    // gather_into: out mismatch leaves sentinel buffer intact.
    let mut gather_out = [101i32, 102, 103, 104];
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.gather_into(&[1, 2, 3], &mut gather_out);
    }));
    assert!(res.is_err());
    assert_eq!(gather_out, [101, 102, 103, 104]);

    // gather_rows_into: out mismatch leaves sentinel buffer intact.
    let mut gather_rows_out = [201i32, 202, 203, 204];
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.gather_rows_into(&[1, 2, 3, 4, 5, 6], 2, &mut gather_rows_out);
    }));
    assert!(res.is_err());
    assert_eq!(gather_rows_out, [201, 202, 203, 204]);

    // scatter_into: non-injective and length mismatch leave buffer intact.
    let mut scatter_out = [301i32, 302, 303];
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.scatter_into(&[1, 2, 3], 9, &mut scatter_out);
    }));
    assert!(res.is_err());
    assert_eq!(scatter_out, [301, 302, 303]);

    let res = catch_unwind(AssertUnwindSafe(|| {
        inj.scatter_into(&[1], 9, &mut scatter_out);
    }));
    assert!(res.is_err());
    assert_eq!(scatter_out, [301, 302, 303]);

    // scatter_rows_into: bad fill on bijection, non-injective, and length mismatch.
    let mut scatter_rows_out = [401i32, 402, 403, 404, 405, 406];
    let res = catch_unwind(AssertUnwindSafe(|| {
        bij.scatter_rows_into(&[1, 2, 3, 4], 2, &[9], &mut scatter_rows_out[..4]);
    }));
    assert!(res.is_err());
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.scatter_rows_into(&[1, 2, 3, 4, 5, 6], 2, &[9, 9], &mut scatter_rows_out);
    }));
    assert!(res.is_err());
    let res = catch_unwind(AssertUnwindSafe(|| {
        inj.scatter_rows_into(&[1, 2], 2, &[9, 9], &mut scatter_rows_out);
    }));
    assert!(res.is_err());
    assert_eq!(scatter_rows_out, [401, 402, 403, 404, 405, 406]);

    // fold_into: neither init nor update runs and out remains untouched.
    let mut fold_out = [501i32, 502, 503];
    let mut init_calls = 0usize;
    let mut update_calls = 0usize;
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.fold_into(
            &[1, 2],
            &mut fold_out,
            |i| {
                init_calls += 1;
                i32::try_from(i).unwrap()
            },
            |acc, &v| {
                update_calls += 1;
                *acc += v;
            },
        );
    }));
    assert!(res.is_err());
    assert_eq!(init_calls, 0);
    assert_eq!(update_calls, 0);
    assert_eq!(fold_out, [501, 502, 503]);

    // accumulate_assign: update never runs and acc remains untouched.
    let mut acc = [601i32, 602, 603];
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.accumulate_assign(&[1, 2], &mut acc, |slot, &v| {
            update_calls += 1;
            *slot += v;
        });
    }));
    assert!(res.is_err());
    assert_eq!(update_calls, 0);
    assert_eq!(acc, [601, 602, 603]);

    // accumulate_rows_assign: zero stride, overflow, and mismatch never invoke update.
    let mut row_acc = [701i32, 702, 703, 704, 705, 706];
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.accumulate_rows_assign(&[1, 2, 3, 4, 5, 6], 0, &mut row_acc, |_, _| {
            update_calls += 1;
        });
    }));
    assert!(res.is_err());
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.accumulate_rows_assign(&[0i32; 0], usize::MAX, &mut row_acc, |_, _| {
            update_calls += 1;
        });
    }));
    assert!(res.is_err());
    let res = catch_unwind(AssertUnwindSafe(|| {
        non_inj.accumulate_rows_assign(&[1, 2, 3, 4], 2, &mut row_acc, |_, _| {
            update_calls += 1;
        });
    }));
    assert!(res.is_err());
    assert_eq!(update_calls, 0);
    assert_eq!(row_acc, [701, 702, 703, 704, 705, 706]);
}
