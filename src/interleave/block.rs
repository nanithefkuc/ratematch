//! Block rectangular, column-permuted, and contiguous sub-block interleavers.

use crate::RateMatchError;
use crate::layout::{self, Bitset};
use crate::schedule::Schedule;
use alloc::vec::Vec;

/// Placement of virtual filler positions when a rectangular interleaver grid
/// is not completely filled (`!len.is_multiple_of(columns)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Padding {
    /// Virtual filler positions occupy the leading cells of the first row
    /// (`0..d` where `d = columns - (len % columns)`), shifting real indices
    /// rightward.
    Leading,
    /// Virtual filler positions occupy the trailing cells of the last row, so
    /// the first `len % columns` columns carry one extra real element.
    Trailing,
}

fn validate_column_permutation(order: &[u32]) -> Result<(), RateMatchError> {
    let c_len = order.len();
    layout::validate_compact_len(c_len)?;
    let mut seen = Bitset::try_new(c_len)?;

    for (pos, &col) in order.iter().enumerate() {
        let idx = col as usize;
        if idx >= c_len {
            return Err(RateMatchError::IndexOutOfRange {
                position: pos,
                index: col,
                bound: c_len,
            });
        }
        if !seen.insert(idx) {
            return Err(RateMatchError::NotPermutation { index: col });
        }
    }

    Ok(())
}

fn collect_columns(
    len: usize,
    cols: usize,
    padding: Padding,
    columns: impl Iterator<Item = usize>,
) -> Result<(Vec<u32>, Vec<u32>), RateMatchError> {
    let mut tx = layout::checked_vec_with_capacity::<u32>(len)?;
    let mut inv = layout::try_zeroed_u32(len)?;
    let q = len / cols;
    let s = len % cols;
    let cols_u64 = cols as u64;

    if padding == Padding::Trailing || s == 0 {
        for c in columns {
            let rows = q + usize::from(c < s);
            for r in 0..rows {
                #[allow(clippy::cast_possible_truncation)]
                let idx = ((r as u64) * cols_u64 + (c as u64)) as u32;
                #[allow(clippy::cast_possible_truncation)]
                let pos = tx.len() as u32;
                tx.push(idx);
                inv[idx as usize] = pos;
            }
        }
    } else {
        let d = cols - s;
        let d_u64 = d as u64;
        for c in columns {
            let r_start = usize::from(c < d);
            for r in r_start..=q {
                #[allow(clippy::cast_possible_truncation)]
                let idx = ((r as u64) * cols_u64 + (c as u64) - d_u64) as u32;
                #[allow(clippy::cast_possible_truncation)]
                let pos = tx.len() as u32;
                tx.push(idx);
                inv[idx as usize] = pos;
            }
        }
    }

    Ok((tx, inv))
}

fn build_subblocks(
    len: usize,
    block_order: &[u32],
) -> Result<(Vec<u32>, Vec<u32>), RateMatchError> {
    let mut tx = layout::checked_vec_with_capacity::<u32>(len)?;
    let mut inv = layout::try_zeroed_u32(len)?;
    let block_size = len / block_order.len();

    for &blk in block_order {
        let start = (blk as usize) * block_size;
        let end = start + block_size;
        for (idx, inv_slot) in inv.iter_mut().enumerate().take(end).skip(start) {
            #[allow(clippy::cast_possible_truncation)]
            let pos = tx.len() as u32;
            #[allow(clippy::cast_possible_truncation)]
            let idx_u32 = idx as u32;
            tx.push(idx_u32);
            *inv_slot = pos;
        }
    }

    Ok((tx, inv))
}

/// Constructs a rectangular row-write / column-read interleaver of length `len`
/// across `columns` columns, placing virtual filler positions per `padding`.
///
/// Work scales linearly with `len` even when `columns > len`.
///
/// # Errors
///
/// - Returns [`RateMatchError::ZeroColumns`] if `columns == 0`.
/// - Returns [`RateMatchError::GeometryOverflow`] if `len` exceeds compact
///   `u32` or platform allocation limits.
/// - Returns [`RateMatchError::ReserveFailed`] if the allocator rejects the
///   exact buffer reservation.
pub fn rectangular(
    len: usize,
    columns: usize,
    padding: Padding,
) -> Result<Schedule, RateMatchError> {
    if columns == 0 {
        return Err(RateMatchError::ZeroColumns);
    }
    layout::validate_schedule_geometry(len, len)?;
    if len == 0 {
        return Schedule::identity(0);
    }

    let q = len / columns;
    let s = len % columns;
    if columns == 1 || (q == 0 && (padding == Padding::Trailing || s != 0)) || (q == 1 && s == 0) {
        return Schedule::identity(len);
    }

    let effective_cols = if padding == Padding::Trailing || s == 0 {
        columns.min(len)
    } else {
        columns
    };
    let (tx, inv) = collect_columns(len, columns, padding, 0..effective_cols)?;
    if q >= 2 {
        Schedule::from_validated_bijection(tx, inv)
    } else {
        Schedule::from_validated_bijection_with_run_scan(tx, inv)
    }
}

/// Constructs a rectangular interleaver of length `len` whose columns are
/// read out in the permutation order `column_order`.
///
/// # Errors
///
/// - Returns [`RateMatchError::ZeroColumns`] if `column_order` is empty.
/// - Returns [`RateMatchError::GeometryOverflow`] if `len` or
///   `column_order.len()` exceeds compact `u32` or platform allocation limits.
/// - Returns [`RateMatchError::IndexOutOfRange`] if any entry in
///   `column_order` is at least `column_order.len()`.
/// - Returns [`RateMatchError::NotPermutation`] if `column_order` contains a
///   repeated column index.
/// - Returns [`RateMatchError::ReserveFailed`] if the allocator rejects a
///   required buffer reservation.
pub fn permuted_columns(
    len: usize,
    column_order: &[u32],
    padding: Padding,
) -> Result<Schedule, RateMatchError> {
    if column_order.is_empty() {
        return Err(RateMatchError::ZeroColumns);
    }
    layout::validate_schedule_geometry(len, len)?;
    validate_column_permutation(column_order)?;
    if len == 0 {
        return Schedule::identity(0);
    }

    let cols = column_order.len();
    if cols == 1 {
        return Schedule::identity(len);
    }
    let (tx, inv) = collect_columns(len, cols, padding, column_order.iter().map(|&c| c as usize))?;
    if len / cols >= 2 {
        Schedule::from_validated_bijection(tx, inv)
    } else {
        Schedule::from_validated_bijection_with_run_scan(tx, inv)
    }
}

/// Constructs a contiguous sub-block permutation interleaver partitioning `len`
/// into `block_order.len()` equal-sized blocks emitted in `block_order`.
///
/// # Errors
///
/// - Returns [`RateMatchError::ZeroColumns`] if `block_order` is empty.
/// - Returns [`RateMatchError::GeometryOverflow`] if `len` or
///   `block_order.len()` exceeds compact `u32` or platform allocation limits.
/// - Returns [`RateMatchError::IndexOutOfRange`] if any entry in `block_order`
///   is at least `block_order.len()`.
/// - Returns [`RateMatchError::NotPermutation`] if `block_order` contains a
///   repeated block index.
/// - Returns [`RateMatchError::UnevenSubblocks`] if `len` is not divisible by
///   `block_order.len()`.
/// - Returns [`RateMatchError::ReserveFailed`] if the allocator rejects a
///   required buffer reservation.
pub fn subblocks(len: usize, block_order: &[u32]) -> Result<Schedule, RateMatchError> {
    if block_order.is_empty() {
        return Err(RateMatchError::ZeroColumns);
    }
    layout::validate_schedule_geometry(len, len)?;
    validate_column_permutation(block_order)?;
    let b_len = block_order.len();
    if !len.is_multiple_of(b_len) {
        return Err(RateMatchError::UnevenSubblocks { len, blocks: b_len });
    }
    if len == 0 {
        return Schedule::identity(0);
    }

    let (tx, inv) = build_subblocks(len, block_order)?;
    Schedule::from_validated_subblocks(tx, inv, block_order)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_bijective_schedule(sched: &Schedule, expected_tx: &[u32]) {
        assert_eq!(sched.code_len(), expected_tx.len());
        assert_eq!(sched.tx_len(), expected_tx.len());
        assert!(sched.is_bijective());
        assert_eq!(sched.tx_to_code(), expected_tx);
        for (pos, &code_idx) in expected_tx.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let expected_pos = pos as u32;
            assert_eq!(sched.fibre(code_idx as usize), &[expected_pos]);
        }
        let inv = sched.inverse().expect("bijective schedule must invert");
        assert_eq!(sched.then(&inv), Schedule::identity(expected_tx.len()));
    }

    #[test]
    fn column_permutation_validation_precedence() {
        assert_eq!(validate_column_permutation(&[2, 0, 1]), Ok(()));
        assert_eq!(
            validate_column_permutation(&[1, 1, 5]),
            Err(RateMatchError::NotPermutation { index: 1 })
        );
        assert_eq!(
            validate_column_permutation(&[0, 3, 0]),
            Err(RateMatchError::IndexOutOfRange {
                position: 1,
                index: 3,
                bound: 3,
            })
        );
    }

    #[test]
    fn rectangular_error_precedence_and_empty() {
        assert_eq!(
            rectangular(usize::MAX, 0, Padding::Trailing),
            Err(RateMatchError::ZeroColumns)
        );
        assert_eq!(
            rectangular(usize::MAX, 3, Padding::Leading),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: 1,
            })
        );
        assert_eq!(rectangular(0, 3, Padding::Trailing), Schedule::identity(0));
        assert_eq!(rectangular(0, 3, Padding::Leading), Schedule::identity(0));
    }

    #[test]
    fn rectangular_padding_cases_and_wide_columns() {
        // Divisible case (s == 0): Leading and Trailing match.
        let s_t = rectangular(6, 3, Padding::Trailing).unwrap();
        let s_l = rectangular(6, 3, Padding::Leading).unwrap();
        assert_bijective_schedule(&s_t, &[0, 3, 1, 4, 2, 5]);
        assert_eq!(s_l, s_t);

        // Non-divisible trailing (len = 7, cols = 3).
        let s_nondiv_t = rectangular(7, 3, Padding::Trailing).unwrap();
        assert_bijective_schedule(&s_nondiv_t, &[0, 3, 6, 1, 4, 2, 5]);

        // Non-divisible leading (len = 7, cols = 3).
        let s_nondiv_l = rectangular(7, 3, Padding::Leading).unwrap();
        assert_bijective_schedule(&s_nondiv_l, &[1, 4, 2, 5, 0, 3, 6]);

        // columns > len (q == 0): O(len) for both paddings.
        assert_eq!(
            rectangular(4, usize::MAX, Padding::Leading),
            Schedule::identity(4)
        );
        assert_eq!(
            rectangular(4, usize::MAX, Padding::Trailing),
            Schedule::identity(4)
        );
        assert_eq!(rectangular(1, 3, Padding::Leading), Schedule::identity(1));
        assert_eq!(rectangular(1, 3, Padding::Trailing), Schedule::identity(1));

        // q == 1, s == 0 is identity; q == 1, s != 0 matches from_indices canonically (including runs).
        assert_eq!(
            rectangular(16, 16, Padding::Trailing),
            Schedule::identity(16)
        );
        let rect_run = rectangular(33, 32, Padding::Trailing).unwrap();
        assert_eq!(
            rect_run,
            Schedule::from_indices(33, rect_run.tx_to_code()).unwrap()
        );
    }

    #[test]
    fn permuted_columns_cases_and_q_zero_no_shortcut() {
        // Error precedence: empty -> geometry -> permutation -> len == 0.
        assert_eq!(
            permuted_columns(usize::MAX, &[], Padding::Trailing),
            Err(RateMatchError::ZeroColumns)
        );
        assert_eq!(
            permuted_columns(usize::MAX, &[5], Padding::Trailing),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: 1,
            })
        );
        assert_eq!(
            permuted_columns(0, &[1, 1], Padding::Leading),
            Err(RateMatchError::NotPermutation { index: 1 })
        );
        assert_eq!(
            permuted_columns(0, &[2, 0], Padding::Leading),
            Err(RateMatchError::IndexOutOfRange {
                position: 0,
                index: 2,
                bound: 2,
            })
        );
        assert_eq!(
            permuted_columns(0, &[1, 0], Padding::Leading),
            Schedule::identity(0)
        );

        // q == 0 must NOT shortcut to identity for either padding.
        let order_q0 = [3, 0, 2, 1];
        let s_q0_tr = permuted_columns(2, &order_q0, Padding::Trailing).unwrap();
        assert_bijective_schedule(&s_q0_tr, &[0, 1]);

        let s_q0_ld = permuted_columns(2, &order_q0, Padding::Leading).unwrap();
        assert_bijective_schedule(&s_q0_ld, &[1, 0]);

        // Trailing with q == 0 and reversed active columns.
        let order_rev = [4, 2, 0, 3, 1];
        let s_rev_tr = permuted_columns(3, &order_rev, Padding::Trailing).unwrap();
        assert_bijective_schedule(&s_rev_tr, &[2, 0, 1]);
        let s_rev_ld = permuted_columns(3, &order_rev, Padding::Leading).unwrap();
        assert_bijective_schedule(&s_rev_ld, &[2, 0, 1]);

        // q >= 1 leading and trailing with column permutation.
        let order_q2 = [3, 1, 0, 2];
        let s_q2_ld = permuted_columns(10, &order_q2, Padding::Leading).unwrap();
        assert_bijective_schedule(&s_q2_ld, &[1, 5, 9, 3, 7, 2, 6, 0, 4, 8]);
        let s_q2_tr = permuted_columns(10, &order_q2, Padding::Trailing).unwrap();
        assert_bijective_schedule(&s_q2_tr, &[3, 7, 1, 5, 9, 0, 4, 8, 2, 6]);

        // Divisible case (s == 0).
        let s_s0_ld = permuted_columns(6, &[2, 0, 1], Padding::Leading).unwrap();
        let s_s0_tr = permuted_columns(6, &[2, 0, 1], Padding::Trailing).unwrap();
        assert_bijective_schedule(&s_s0_ld, &[2, 5, 0, 3, 1, 4]);
        assert_eq!(s_s0_ld, s_s0_tr);
        assert_eq!(
            permuted_columns(12, &[0], Padding::Leading),
            Schedule::identity(12)
        );
        let asc_16: Vec<u32> = (0..16).collect();
        assert_eq!(
            permuted_columns(16, &asc_16, Padding::Trailing),
            Schedule::identity(16)
        );
    }

    #[test]
    fn subblocks_cases_and_errors() {
        assert_eq!(subblocks(usize::MAX, &[]), Err(RateMatchError::ZeroColumns));
        assert_eq!(
            subblocks(usize::MAX, &[2]),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: 1,
            })
        );
        assert_eq!(
            subblocks(6, &[1, 1]),
            Err(RateMatchError::NotPermutation { index: 1 })
        );
        assert_eq!(
            subblocks(5, &[1, 0]),
            Err(RateMatchError::UnevenSubblocks { len: 5, blocks: 2 })
        );
        assert_eq!(
            subblocks(0, &[1, 1]),
            Err(RateMatchError::NotPermutation { index: 1 })
        );
        assert_eq!(subblocks(0, &[1, 0]), Schedule::identity(0));
        assert_eq!(subblocks(4, &[0]), Schedule::identity(4));

        let s = subblocks(12, &[2, 0, 1]).unwrap();
        assert_bijective_schedule(&s, &[8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7]);
    }
}
