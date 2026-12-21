//! Algebraic interleavers: power-of-two bit-reversal and quadratic permutation
//! polynomials (QPP).

use crate::RateMatchError;
use crate::layout;
use crate::schedule::Schedule;
use alloc::vec::Vec;

const UNSEEN: u32 = u32::MAX;

struct QppRecurrence {
    cur: u64,
    step: u64,
    delta2: u64,
    k: u64,
}

impl QppRecurrence {
    #[inline]
    fn new(k: u32, f1: u32, f2: u32) -> Self {
        debug_assert!(k > 0);
        let k_u64 = u64::from(k);
        let f1_u64 = u64::from(f1);
        let f2_u64 = u64::from(f2);
        Self {
            cur: 0,
            step: (f1_u64 + f2_u64) % k_u64,
            delta2: (2 * f2_u64) % k_u64,
            k: k_u64,
        }
    }

    #[inline]
    fn step(&mut self) -> u32 {
        #[allow(clippy::cast_possible_truncation)]
        let out = self.cur as u32;

        let mut next_cur = self.cur + self.step;
        if next_cur >= self.k {
            next_cur -= self.k;
        }
        self.cur = next_cur;

        let mut next_step = self.step + self.delta2;
        if next_step >= self.k {
            next_step -= self.k;
        }
        self.step = next_step;

        out
    }
}

fn build_bit_reversal(len: usize) -> Result<(Vec<u32>, Vec<u32>), RateMatchError> {
    let mut tx = layout::checked_vec_with_capacity::<u32>(len)?;
    let mut inv = layout::try_zeroed_u32(len)?;
    let m = len.trailing_zeros();
    let shift = 32 - m;

    for j in 0..len {
        #[allow(clippy::cast_possible_truncation)]
        let j_u32 = j as u32;
        let rev = j_u32.reverse_bits() >> shift;
        tx.push(rev);
        inv[rev as usize] = j_u32;
    }

    Ok((tx, inv))
}

fn build_qpp(n_u32: u32, f1: u32, f2: u32) -> Result<(Vec<u32>, Vec<u32>), RateMatchError> {
    let len = n_u32 as usize;
    let mut inv = layout::try_filled_u32(len, UNSEEN)?;
    let mut tx = layout::checked_vec_with_capacity::<u32>(len)?;
    let mut rec = QppRecurrence::new(n_u32, f1, f2);

    for j in 0..len {
        let val = rec.step();
        let slot = &mut inv[val as usize];
        if *slot != UNSEEN {
            return Err(RateMatchError::NotPermutation { index: val });
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            *slot = j as u32;
        }
        tx.push(val);
    }

    Ok((tx, inv))
}

/// Constructs a bit-reversal interleaver of positive power-of-two length `len`.
///
/// Output position `j` reads from code index `reverse_bits_m(j)`, where
/// `m = log2(len)`.
///
/// # Errors
///
/// - Returns [`RateMatchError::NotPowerOfTwo`] if `len == 0` or `len` is not a
///   power of two.
/// - Returns [`RateMatchError::GeometryOverflow`] if `len` exceeds compact
///   `u32` or platform allocation limits.
/// - Returns [`RateMatchError::ReserveFailed`] if the allocator rejects the
///   exact buffer reservation.
pub fn bit_reversal(len: usize) -> Result<Schedule, RateMatchError> {
    if len == 0 || !len.is_power_of_two() {
        return Err(RateMatchError::NotPowerOfTwo { len });
    }
    layout::validate_schedule_geometry(len, len)?;
    if len == 1 {
        return Schedule::identity(1);
    }

    let (tx, inv) = build_bit_reversal(len)?;
    Schedule::from_validated_bijection(tx, inv)
}

/// Constructs a quadratic permutation polynomial (QPP) interleaver of length
/// `len` defined by `pi(j) = (f1 * j + f2 * j^2) mod len`.
///
/// Uses a modular finite-difference recurrence and verifies bijectivity in a
/// single pass over `0..len`.
///
/// # Errors
///
/// - Returns [`RateMatchError::GeometryOverflow`] if `len` exceeds compact
///   `u32` or platform allocation limits.
/// - Returns [`RateMatchError::ReserveFailed`] if the allocator rejects the
///   exact buffer reservation.
/// - Returns [`RateMatchError::NotPermutation`] if the polynomial collides on
///   `0..len` (with `index` equal to the first repeated image).
pub fn qpp(len: usize, f1: u32, f2: u32) -> Result<Schedule, RateMatchError> {
    let (n_u32, _) = layout::validate_schedule_geometry(len, len)?;
    if len == 0 {
        return Schedule::identity(0);
    }
    if len == 1 {
        return Schedule::identity(1);
    }
    let k_u64 = u64::from(n_u32);
    if (2 * u64::from(f2)) % k_u64 == 0 && (u64::from(f1) + u64::from(f2)) % k_u64 == 1 {
        return Schedule::identity(len);
    }

    let (tx, inv) = build_qpp(n_u32, f1, f2)?;
    Schedule::from_validated_bijection(tx, inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_reversal_valid_and_errors() {
        assert_eq!(
            bit_reversal(0),
            Err(RateMatchError::NotPowerOfTwo { len: 0 })
        );
        assert_eq!(
            bit_reversal(3),
            Err(RateMatchError::NotPowerOfTwo { len: 3 })
        );
        assert_eq!(
            bit_reversal(6),
            Err(RateMatchError::NotPowerOfTwo { len: 6 })
        );
        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            bit_reversal(1usize << 32),
            Err(RateMatchError::GeometryOverflow {
                count: 1usize << 32,
                factor: 1,
            })
        );
        #[cfg(target_pointer_width = "32")]
        assert_eq!(
            bit_reversal(1usize << 31),
            Err(RateMatchError::GeometryOverflow {
                count: (1usize << 31) + 1,
                factor: 4,
            })
        );

        assert_eq!(bit_reversal(1), Schedule::identity(1));
        assert_eq!(bit_reversal(2), Schedule::identity(2));

        let s4 = bit_reversal(4).unwrap();
        assert_eq!(s4.tx_to_code(), &[0, 2, 1, 3]);
        assert!(s4.is_bijective());
        assert_eq!(s4.inverse().unwrap(), s4);

        let s8 = bit_reversal(8).unwrap();
        assert_eq!(s8.tx_to_code(), &[0, 4, 2, 6, 1, 5, 3, 7]);
        assert!(s8.is_bijective());
        assert_eq!(s8.inverse().unwrap(), s8);
        assert_eq!(s8.fibre(1), &[4]);
        assert_eq!(s8.fibre(4), &[1]);

        let s16 = bit_reversal(16).unwrap();
        assert_eq!(
            s16.tx_to_code(),
            &[0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15]
        );
        assert!(s16.is_bijective());
        assert_eq!(s16.inverse().unwrap(), s16);
    }

    #[test]
    fn qpp_recurrence_matches_u128_prefix() {
        let moduli = [2u32, 3, 4, 7, 8, 16, 31, 32, u32::MAX - 1, u32::MAX];
        let coeffs = [0u32, 1, u32::MAX];

        for &k in &moduli {
            let prefix_len = (k as usize).min(64);
            let k_u128 = u128::from(k);
            for &f1 in &coeffs {
                for &f2 in &coeffs {
                    let mut rec = QppRecurrence::new(k, f1, f2);
                    for j in 0..prefix_len {
                        let j_u128 = j as u128;
                        #[allow(clippy::cast_possible_truncation)]
                        let expected = ((u128::from(f1) * j_u128
                            + u128::from(f2) * j_u128 * j_u128)
                            % k_u128) as u32;
                        assert_eq!(rec.step(), expected, "k={k}, f1={f1}, f2={f2}, j={j}");
                    }
                }
            }
        }
    }

    #[test]
    fn qpp_valid_and_error_cases() {
        assert_eq!(
            qpp(usize::MAX, 1, 0),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: 1,
            })
        );
        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            qpp((u32::MAX as usize) + 1, 1, 0),
            Err(RateMatchError::GeometryOverflow {
                count: (u32::MAX as usize) + 1,
                factor: 1,
            })
        );

        assert_eq!(qpp(0, 7, 11), Schedule::identity(0));
        assert_eq!(qpp(1, 7, 11), Schedule::identity(1));
        assert_eq!(qpp(16, 1, 0), Schedule::identity(16));
        assert_eq!(qpp(8, 5, 4), Schedule::identity(8));

        // Non-permutations report first repeated image.
        assert_eq!(
            qpp(4, 0, 0),
            Err(RateMatchError::NotPermutation { index: 0 })
        );
        assert_eq!(
            qpp(8, 1, 1),
            Err(RateMatchError::NotPermutation { index: 4 })
        );
        assert_eq!(
            qpp(6, 1, 3),
            Err(RateMatchError::NotPermutation { index: 0 })
        );

        let s8 = qpp(8, 1, 2).unwrap();
        assert_eq!(s8.tx_to_code(), &[0, 3, 2, 5, 4, 7, 6, 1]);
        assert!(s8.is_bijective());
        assert_eq!(s8.then(&s8.inverse().unwrap()), Schedule::identity(8));

        let s16 = qpp(16, 3, 4).unwrap();
        assert_eq!(
            s16.tx_to_code(),
            &[0, 7, 6, 13, 12, 3, 2, 9, 8, 15, 14, 5, 4, 11, 10, 1]
        );
        assert!(s16.is_bijective());
        assert_eq!(s16.fibre(7), &[1]);
        assert_eq!(s16.then(&s16.inverse().unwrap()), Schedule::identity(16));

        let s40 = qpp(40, 3, 10).unwrap();
        assert!(s40.is_bijective());
        assert_eq!(s40.then(&s40.inverse().unwrap()), Schedule::identity(40));
    }
}
