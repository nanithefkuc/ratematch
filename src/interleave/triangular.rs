//! Upper-triangular column-read interleaver.

use crate::RateMatchError;
use crate::layout;
use crate::schedule::Schedule;
use alloc::vec::Vec;

/// Returns the smallest triangle side `t` satisfying `t * (t + 1) / 2 >= len`.
fn triangle_side(len: u32) -> u64 {
    let mut lo = 0u64;
    let mut hi = 92_682u64;
    let target = u128::from(len);

    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let cells = u128::from(mid) * u128::from(mid + 1) / 2;
        if cells < target {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }

    lo
}

fn build_triangular(n: u32) -> Result<(Vec<u32>, Vec<u32>), RateMatchError> {
    let len = n as usize;
    let mut tx = layout::checked_vec_with_capacity::<u32>(len)?;
    let mut inv = layout::try_zeroed_u32(len)?;

    let t = triangle_side(n);
    let n_u64 = u64::from(n);
    for c in 0..t {
        let mut p = c;
        for r in 0..(t - c) {
            if p >= n_u64 {
                break;
            }
            #[allow(clippy::cast_possible_truncation)]
            let idx = p as u32;
            #[allow(clippy::cast_possible_truncation)]
            let j = tx.len() as u32;
            tx.push(idx);
            inv[idx as usize] = j;
            p += t - r;
        }
    }

    Ok((tx, inv))
}

/// Constructs an upper-triangular row-write / column-read interleaver of
/// length `len`.
///
/// The input sequence is written row-by-row into the smallest right triangle
/// of side `t` with `t * (t + 1) / 2 >= len`, then read column-by-column from
/// top to bottom, skipping unwritten trailing cells.
///
/// # Errors
///
/// - Returns [`RateMatchError::GeometryOverflow`] if `len` exceeds compact
///   `u32` or platform allocation limits.
/// - Returns [`RateMatchError::ReserveFailed`] if the allocator rejects the
///   exact buffer reservation.
pub fn triangular(len: usize) -> Result<Schedule, RateMatchError> {
    let (n, _) = layout::validate_schedule_geometry(len, len)?;
    if len == 0 {
        return Schedule::identity(0);
    }

    let (tx, inv) = build_triangular(n)?;
    Schedule::from_validated_bijection(tx, inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_side_small_and_u32_boundaries() {
        let small = [
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 2),
            (4, 3),
            (5, 3),
            (6, 3),
            (7, 4),
            (10, 4),
            (11, 5),
        ];
        for (len, expected) in small {
            assert_eq!(triangle_side(len), expected, "len={len}");
        }

        // 92_681 * 92_682 / 2 = 4_294_930_221
        assert_eq!(triangle_side(4_294_930_220), 92_681);
        assert_eq!(triangle_side(4_294_930_221), 92_681);
        assert_eq!(triangle_side(4_294_930_222), 92_682);
        assert_eq!(triangle_side(u32::MAX), 92_682);
    }

    #[test]
    fn triangular_schedules_and_errors() {
        assert_eq!(
            triangular(usize::MAX),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: 1,
            })
        );
        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            triangular((u32::MAX as usize) + 1),
            Err(RateMatchError::GeometryOverflow {
                count: (u32::MAX as usize) + 1,
                factor: 1,
            })
        );

        assert_eq!(triangular(0), Schedule::identity(0));
        assert_eq!(triangular(1), Schedule::identity(1));
        assert_eq!(triangular(2), Schedule::identity(2));

        let s3 = triangular(3).unwrap();
        assert_eq!(s3.tx_to_code(), &[0, 2, 1]);
        assert!(s3.is_bijective());

        let s6 = triangular(6).unwrap();
        assert_eq!(s6.tx_to_code(), &[0, 3, 5, 1, 4, 2]);
        assert_eq!(s6.inverse().unwrap(), s6);

        let s7 = triangular(7).unwrap();
        assert_eq!(s7.tx_to_code(), &[0, 4, 1, 5, 2, 6, 3]);
        assert_eq!(s7.inverse().unwrap().tx_to_code(), &[0, 2, 4, 6, 1, 3, 5]);

        let s10 = triangular(10).unwrap();
        assert_eq!(s10.tx_to_code(), &[0, 4, 7, 9, 1, 5, 8, 2, 6, 3]);

        for n in 0..=15 {
            let s = triangular(n).unwrap();
            assert!(s.is_bijective());
            let inv = s.inverse().unwrap();
            assert_eq!(s.then(&inv), Schedule::identity(n));
        }
    }
}
