use crate::RateMatchError;
use crate::layout::{self, Bitset};
use alloc::vec::Vec;

pub(crate) const UNSEEN: u32 = u32::MAX;

pub(super) fn mark_distinct_indices(
    bitset: &mut Bitset,
    bound: usize,
    indices: &[u32],
) -> Result<(), RateMatchError> {
    for (pos, &idx) in indices.iter().enumerate() {
        let coord = idx as usize;
        if coord >= bound {
            return Err(RateMatchError::IndexOutOfRange {
                position: pos,
                index: idx,
                bound,
            });
        }
        if !bitset.insert(coord) {
            return Err(RateMatchError::DuplicateIndex { index: idx });
        }
    }
    Ok(())
}

/// An immutable finite coordinate map from transmitted positions `0..tx_len`
/// to mother-codeword coordinates `0..code_len` with eager CSR inverse fibres.
///
/// Each mother coordinate `i` in `0..code_len` owns an ordered inverse fibre
/// [`Schedule::fibre`] containing every transmitted position `j` in `0..tx_len`
/// that maps to `i`, in strictly ascending order of `j`.
#[derive(Debug, PartialEq, Eq)]
pub struct Schedule {
    code_len: u32,
    tx_to_code: Vec<u32>,
    fibre_offsets: Vec<u32>,
    fibre_positions: Vec<u32>,
    distinct: u32,
    max_multiplicity: u32,
}

impl Schedule {
    /// Builds a [`Schedule`] from an already validated forward index vector
    /// using reverse-stable 3-vector CSR construction.
    pub(crate) fn from_validated_tx(
        code_len: usize,
        tx_to_code: Vec<u32>,
    ) -> Result<Self, RateMatchError> {
        let tx_len = tx_to_code.len();
        let (code_len_u32, tx_len_u32) = layout::validate_schedule_geometry(code_len, tx_len)?;
        debug_assert!(tx_to_code.iter().all(|&i| (i as usize) < code_len));

        let mut offsets = layout::try_zeroed_u32(code_len + 1)?;
        let mut positions = layout::try_zeroed_u32(tx_len)?;

        for &i in &tx_to_code {
            offsets[i as usize + 1] += 1;
        }

        let mut distinct = 0u32;
        let mut max_multiplicity = 0u32;
        for i in 0..code_len {
            let d = offsets[i + 1];
            distinct += u32::from(d != 0);
            max_multiplicity = max_multiplicity.max(d);
            offsets[i + 1] += offsets[i];
        }

        #[allow(clippy::cast_possible_truncation)]
        for (j, &i) in tx_to_code.iter().enumerate().rev() {
            let end = &mut offsets[i as usize + 1];
            *end -= 1;
            positions[*end as usize] = j as u32;
        }

        offsets.copy_within(1.., 0);
        offsets[code_len] = tx_len_u32;

        Ok(Self {
            code_len: code_len_u32,
            tx_to_code,
            fibre_offsets: offsets,
            fibre_positions: positions,
            distinct,
            max_multiplicity,
        })
    }

    /// Builds a bijective [`Schedule`] directly from validated forward and
    /// inverse permutation vectors.
    pub(crate) fn from_validated_bijection(
        tx_to_code: Vec<u32>,
        fibre_positions: Vec<u32>,
    ) -> Result<Self, RateMatchError> {
        let n = tx_to_code.len();
        debug_assert_eq!(n, fibre_positions.len());
        let (n_u32, _) = layout::validate_schedule_geometry(n, n)?;
        let mut fibre_offsets = layout::checked_vec_with_capacity::<u32>(n + 1)?;
        for i in 0..=n_u32 {
            fibre_offsets.push(i);
        }
        Ok(Self {
            code_len: n_u32,
            tx_to_code,
            fibre_offsets,
            fibre_positions,
            distinct: n_u32,
            max_multiplicity: u32::from(n > 0),
        })
    }

    /// Constructs a [`Schedule`] from an explicit mother-domain length
    /// `code_len` and transmitted-to-code index mapping `tx_to_code`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `code_len`, `tx_to_code.len()`,
    ///   or internal CSR layouts exceed compact limits.
    /// - [`RateMatchError::IndexOutOfRange`] if any entry in `tx_to_code` is
    ///   greater than or equal to `code_len` (first offending position).
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn from_indices(code_len: usize, tx_to_code: &[u32]) -> Result<Self, RateMatchError> {
        layout::validate_schedule_geometry(code_len, tx_to_code.len())?;
        for (pos, &idx) in tx_to_code.iter().enumerate() {
            if (idx as usize) >= code_len {
                return Err(RateMatchError::IndexOutOfRange {
                    position: pos,
                    index: idx,
                    bound: code_len,
                });
            }
        }
        let tx = layout::try_copy_u32(tx_to_code)?;
        Self::from_validated_tx(code_len, tx)
    }

    /// Constructs the identity bijection on `0..n`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `(n, n)` exceeds compact
    ///   schedule geometry limits.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn identity(n: usize) -> Result<Self, RateMatchError> {
        let (n_u32, _) = layout::validate_schedule_geometry(n, n)?;
        let mut tx_to_code = layout::checked_vec_with_capacity::<u32>(n)?;
        let mut fibre_positions = layout::checked_vec_with_capacity::<u32>(n)?;
        let mut fibre_offsets = layout::checked_vec_with_capacity::<u32>(n + 1)?;
        for i in 0..n_u32 {
            tx_to_code.push(i);
            fibre_positions.push(i);
            fibre_offsets.push(i);
        }
        fibre_offsets.push(n_u32);
        Ok(Self {
            code_len: n_u32,
            tx_to_code,
            fibre_offsets,
            fibre_positions,
            distinct: n_u32,
            max_multiplicity: u32::from(n > 0),
        })
    }

    /// Constructs an injective [`Schedule`] retaining `indices` from `0..n` in
    /// the supplied transmitted order.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `(n, indices.len())` exceeds
    ///   compact schedule geometry limits.
    /// - [`RateMatchError::IndexOutOfRange`] or [`RateMatchError::DuplicateIndex`]
    ///   encountered during left-to-right validation of `indices`.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn keep(n: usize, indices: &[u32]) -> Result<Self, RateMatchError> {
        layout::validate_schedule_geometry(n, indices.len())?;
        let mut seen = Bitset::try_new(n)?;
        mark_distinct_indices(&mut seen, n, indices)?;
        let tx = layout::try_copy_u32(indices)?;
        Self::from_validated_tx(n, tx)
    }

    /// Constructs an injective [`Schedule`] retaining the ascending complement
    /// of `indices` within `0..n`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `n` or internal CSR layouts
    ///   exceed compact geometry limits.
    /// - [`RateMatchError::IndexOutOfRange`] or [`RateMatchError::DuplicateIndex`]
    ///   encountered during left-to-right validation of `indices`.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn drop(n: usize, indices: &[u32]) -> Result<Self, RateMatchError> {
        let n_u32 = layout::validate_compact_len(n)?;
        layout::validate_schedule_geometry(n, 0)?;
        let mut dropped = Bitset::try_new(n)?;
        mark_distinct_indices(&mut dropped, n, indices)?;
        let tx_len = n - dropped.len();
        layout::validate_schedule_geometry(n, tx_len)?;
        let mut tx = layout::checked_vec_with_capacity::<u32>(tx_len)?;
        for i in 0..n_u32 {
            if !dropped.contains(i as usize) {
                tx.push(i);
            }
        }
        Self::from_validated_tx(n, tx)
    }

    /// Constructs a bijective [`Schedule`] from a permutation `indices` of
    /// `0..indices.len()`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `(n, n)` exceeds compact
    ///   schedule geometry limits.
    /// - [`RateMatchError::IndexOutOfRange`] if any index `>= indices.len()`.
    /// - [`RateMatchError::NotPermutation`] if any index repeats.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn permutation(indices: &[u32]) -> Result<Self, RateMatchError> {
        let n = indices.len();
        layout::validate_schedule_geometry(n, n)?;
        let mut fibre_positions = layout::try_filled_u32(n, UNSEEN)?;
        #[allow(clippy::cast_possible_truncation)]
        for (j, &idx) in indices.iter().enumerate() {
            let target = idx as usize;
            if target >= n {
                return Err(RateMatchError::IndexOutOfRange {
                    position: j,
                    index: idx,
                    bound: n,
                });
            }
            if fibre_positions[target] != UNSEEN {
                return Err(RateMatchError::NotPermutation { index: idx });
            }
            fibre_positions[target] = j as u32;
        }
        let tx = layout::try_copy_u32(indices)?;
        Self::from_validated_bijection(tx, fibre_positions)
    }

    /// Constructs a [`Schedule`] repeating `0..n` contiguously `copies` times.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `n`, `n * copies`, or the
    ///   resulting schedule geometry overflows compact limits.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn repeat(n: usize, copies: usize) -> Result<Self, RateMatchError> {
        let (n_u32, _) = layout::validate_schedule_geometry(n, 0)?;
        let tx_len = n
            .checked_mul(copies)
            .ok_or(RateMatchError::GeometryOverflow {
                count: n,
                factor: copies,
            })?;
        layout::validate_schedule_geometry(n, tx_len)?;
        if tx_len == 0 {
            return Self::from_validated_tx(n, Vec::new());
        }
        let mut tx = layout::checked_vec_with_capacity::<u32>(tx_len)?;
        for i in 0..n_u32 {
            tx.push(i);
        }
        while tx.len() < tx_len {
            let copy_len = (tx_len - tx.len()).min(tx.len());
            tx.extend_from_within(..copy_len);
        }
        Self::from_validated_tx(n, tx)
    }

    /// Constructs a circular-buffer selection of length `len` over `0..n`,
    /// starting at physical offset `start`, wrapping around `n`, and skipping
    /// every coordinate in `skip`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `(n, len)` exceeds compact
    ///   schedule geometry limits.
    /// - [`RateMatchError::InvalidStart`] if `(n == 0 && start != 0)` or
    ///   `(n > 0 && start >= n)`.
    /// - [`RateMatchError::IndexOutOfRange`] or [`RateMatchError::DuplicateIndex`]
    ///   encountered while validating `skip` left-to-right.
    /// - [`RateMatchError::NoEligibleCoordinate`] if `len > 0` and all
    ///   coordinates in `0..n` are skipped (including `n == 0`).
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn circular(
        n: usize,
        start: usize,
        len: usize,
        skip: &[u32],
    ) -> Result<Self, RateMatchError> {
        let (n_u32, _) = layout::validate_schedule_geometry(n, len)?;
        if (n == 0 && start != 0) || (n > 0 && start >= n) {
            return Err(RateMatchError::InvalidStart { start, len: n });
        }
        let mut skipped = Bitset::try_new(n)?;
        mark_distinct_indices(&mut skipped, n, skip)?;
        if len == 0 {
            return Self::from_validated_tx(n, Vec::new());
        }
        let eligible = n - skipped.len();
        if eligible == 0 {
            return Err(RateMatchError::NoEligibleCoordinate);
        }
        let mut tx = layout::checked_vec_with_capacity::<u32>(len)?;
        let first_cycle = len.min(eligible);
        #[allow(clippy::cast_possible_truncation)]
        let start_u32 = start as u32;
        for i in (start_u32..n_u32).chain(0..start_u32) {
            if !skipped.contains(i as usize) {
                tx.push(i);
                if tx.len() == first_cycle {
                    break;
                }
            }
        }
        while tx.len() < len {
            let copy_len = (len - tx.len()).min(tx.len());
            tx.extend_from_within(..copy_len);
        }
        Self::from_validated_tx(n, tx)
    }

    /// Extracts a contiguous transmitted sub-window `range` while preserving
    /// the mother-domain length `self.code_len()`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::InvalidWindow`] if `range.start > range.end` or
    ///   `range.end > self.tx_len()`.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn window(&self, range: core::ops::Range<usize>) -> Result<Self, RateMatchError> {
        if range.start > range.end || range.end > self.tx_len() {
            return Err(RateMatchError::InvalidWindow {
                start: range.start,
                end: range.end,
                len: self.tx_len(),
            });
        }
        let tx = layout::try_copy_u32(&self.tx_to_code[range])?;
        Self::from_validated_tx(self.code_len(), tx)
    }

    /// Composes `self` followed by `next`: for each `j` in `0..next.tx_len()`,
    /// maps `j -> self.tx_to_code()[next.tx_to_code()[j]]` over mother length
    /// `self.code_len()`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::LengthMismatch`] if `self.tx_len() != next.code_len()`.
    /// - [`RateMatchError::GeometryOverflow`] if `(self.code_len(), next.tx_len())`
    ///   exceeds compact geometry limits.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn then(&self, next: &Self) -> Result<Self, RateMatchError> {
        if self.tx_len() != next.code_len() {
            return Err(RateMatchError::LengthMismatch {
                expected: self.tx_len(),
                got: next.code_len(),
            });
        }
        let out_len = next.tx_len();
        layout::validate_schedule_geometry(self.code_len(), out_len)?;
        let mut tx = layout::checked_vec_with_capacity::<u32>(out_len)?;
        for &k in next.tx_to_code() {
            tx.push(self.tx_to_code[k as usize]);
        }
        Self::from_validated_tx(self.code_len(), tx)
    }

    /// Returns the inverse bijection of `self`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::NotBijective`] if `!self.is_bijective()`.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn inverse(&self) -> Result<Self, RateMatchError> {
        if !self.is_bijective() {
            return Err(RateMatchError::NotBijective);
        }
        let tx_to_code = layout::try_copy_u32(&self.fibre_positions)?;
        let fibre_positions = layout::try_copy_u32(&self.tx_to_code)?;
        let fibre_offsets = layout::try_copy_u32(&self.fibre_offsets)?;
        Ok(Self {
            code_len: self.code_len,
            tx_to_code,
            fibre_offsets,
            fibre_positions,
            distinct: self.distinct,
            max_multiplicity: self.max_multiplicity,
        })
    }

    /// Returns the mother-codeword domain length `N`.
    #[inline]
    #[must_use]
    pub fn code_len(&self) -> usize {
        self.code_len as usize
    }

    /// Returns the transmitted block length `M`.
    #[inline]
    #[must_use]
    pub fn tx_len(&self) -> usize {
        self.tx_to_code.len()
    }

    /// Returns the forward coordinate map slice of length `tx_len()`.
    #[inline]
    #[must_use]
    pub fn tx_to_code(&self) -> &[u32] {
        &self.tx_to_code
    }

    /// Returns the strictly ascending transmitted positions mapping to mother
    /// coordinate `code`.
    ///
    /// # Panics
    ///
    /// Panics if `code >= self.code_len()`.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn fibre(&self, code: usize) -> &[u32] {
        let bound = self.code_len();
        assert!(
            code < bound,
            "Schedule::fibre: code coordinate {code} out of range for code_len {bound}"
        );
        let start = self.fibre_offsets[code] as usize;
        let end = self.fibre_offsets[code + 1] as usize;
        &self.fibre_positions[start..end]
    }

    /// Returns the number of transmitted occurrences of mother coordinate `code`.
    ///
    /// # Panics
    ///
    /// Panics if `code >= self.code_len()`.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn multiplicity(&self, code: usize) -> usize {
        let bound = self.code_len();
        assert!(
            code < bound,
            "Schedule::multiplicity: code coordinate {code} out of range for code_len {bound}"
        );
        (self.fibre_offsets[code + 1] - self.fibre_offsets[code]) as usize
    }

    /// Returns the number of distinct mother coordinates transmitted at least
    /// once.
    #[inline]
    #[must_use]
    pub fn transmitted_count(&self) -> usize {
        self.distinct as usize
    }

    /// Returns the number of omitted mother coordinates (`multiplicity(i) == 0`).
    #[inline]
    #[must_use]
    pub fn omitted_count(&self) -> usize {
        (self.code_len - self.distinct) as usize
    }

    /// Returns the maximum fibre multiplicity across all mother coordinates,
    /// or `0` when `tx_len() == 0`.
    #[inline]
    #[must_use]
    pub fn max_multiplicity(&self) -> usize {
        self.max_multiplicity as usize
    }

    /// Returns `true` if every mother coordinate appears at most once.
    #[inline]
    #[must_use]
    pub fn is_injective(&self) -> bool {
        self.max_multiplicity <= 1
    }

    /// Returns `true` if every mother coordinate appears at least once.
    #[inline]
    #[must_use]
    pub fn is_surjective(&self) -> bool {
        self.distinct == self.code_len
    }

    /// Returns `true` if the schedule is a bijection (`0..code_len` onto itself).
    #[inline]
    #[must_use]
    pub fn is_bijective(&self) -> bool {
        self.is_injective() && self.is_surjective()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_identity_properties() {
        let empty = Schedule::identity(0).expect("empty identity");
        assert_eq!(empty.code_len(), 0);
        assert_eq!(empty.tx_len(), 0);
        assert!(empty.tx_to_code().is_empty());
        assert_eq!(empty.transmitted_count(), 0);
        assert_eq!(empty.omitted_count(), 0);
        assert_eq!(empty.max_multiplicity(), 0);
        assert!(empty.is_injective());
        assert!(empty.is_surjective());
        assert!(empty.is_bijective());
        assert_eq!(empty.inverse().unwrap(), empty);

        let id = Schedule::identity(4).expect("identity 4");
        assert_eq!(id.tx_to_code(), &[0, 1, 2, 3]);
        assert_eq!(id.transmitted_count(), 4);
        assert_eq!(id.omitted_count(), 0);
        assert_eq!(id.max_multiplicity(), 1);
        assert!(id.is_bijective());
        for (i, &expected) in [0u32, 1, 2, 3].iter().enumerate() {
            assert_eq!(id.fibre(i), &[expected]);
            assert_eq!(id.multiplicity(i), 1);
        }
        assert_eq!(id.inverse().unwrap(), id);
    }

    #[test]
    fn from_indices_reverse_stable_csr_and_errors() {
        let s = Schedule::from_indices(4, &[2, 0, 2, 2]).expect("valid schedule");
        assert_eq!(s.code_len(), 4);
        assert_eq!(s.tx_len(), 4);
        assert_eq!(s.fibre(0), &[1]);
        assert!(s.fibre(1).is_empty());
        assert_eq!(s.fibre(2), &[0, 2, 3]);
        assert!(s.fibre(3).is_empty());
        assert_eq!(s.multiplicity(1), 0);
        assert_eq!(s.multiplicity(2), 3);
        assert_eq!(s.transmitted_count(), 2);
        assert_eq!(s.omitted_count(), 2);
        assert_eq!(s.max_multiplicity(), 3);
        assert!(!s.is_injective());
        assert!(!s.is_surjective());
        assert!(!s.is_bijective());
        assert_eq!(s.inverse(), Err(RateMatchError::NotBijective));

        assert_eq!(
            Schedule::from_indices(0, &[0]),
            Err(RateMatchError::IndexOutOfRange {
                position: 0,
                index: 0,
                bound: 0,
            })
        );
        assert_eq!(
            Schedule::from_indices(3, &[1, 5, 4]),
            Err(RateMatchError::IndexOutOfRange {
                position: 1,
                index: 5,
                bound: 3,
            })
        );
    }

    #[test]
    fn keep_drop_and_permutation_precedence() {
        let kept = Schedule::keep(5, &[3, 1, 4]).unwrap();
        assert_eq!(kept.tx_to_code(), &[3, 1, 4]);
        assert!(kept.is_injective());
        assert!(!kept.is_surjective());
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

        let dropped = Schedule::drop(5, &[3, 1]).unwrap();
        assert_eq!(dropped.tx_to_code(), &[0, 2, 4]);
        assert_eq!(
            Schedule::drop(3, &[2, 2]),
            Err(RateMatchError::DuplicateIndex { index: 2 })
        );

        let perm = Schedule::permutation(&[2, 0, 1]).unwrap();
        assert!(perm.is_bijective());
        let inv = perm.inverse().unwrap();
        assert_eq!(inv.tx_to_code(), &[1, 2, 0]);
        assert_eq!(perm.then(&inv).unwrap(), Schedule::identity(3).unwrap());
        assert_eq!(inv.then(&perm).unwrap(), Schedule::identity(3).unwrap());

        assert_eq!(
            Schedule::permutation(&[1, 1, 2]),
            Err(RateMatchError::NotPermutation { index: 1 })
        );
        assert_eq!(
            Schedule::permutation(&[1, 3, 1]),
            Err(RateMatchError::IndexOutOfRange {
                position: 1,
                index: 3,
                bound: 3,
            })
        );
    }

    #[test]
    fn repeat_circular_window_and_then_precedence() {
        let rep = Schedule::repeat(3, 4).unwrap();
        assert_eq!(rep.tx_to_code(), &[0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2]);
        assert_eq!(Schedule::repeat(0, usize::MAX).unwrap().tx_len(), 0);
        assert_eq!(
            Schedule::repeat(usize::MAX, 0),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: 1,
            })
        );
        assert_eq!(
            Schedule::repeat(1_000_000, usize::MAX),
            Err(RateMatchError::GeometryOverflow {
                count: 1_000_000,
                factor: usize::MAX,
            })
        );

        let circ = Schedule::circular(5, 3, 7, &[1, 3]).unwrap();
        assert_eq!(circ.tx_to_code(), &[4, 0, 2, 4, 0, 2, 4]);
        assert_eq!(Schedule::circular(0, 0, 0, &[]).unwrap().tx_len(), 0);
        assert_eq!(
            Schedule::circular(0, 1, 0, &[]),
            Err(RateMatchError::InvalidStart { start: 1, len: 0 })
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
            Schedule::circular(3, 0, 0, &[1, 1]),
            Err(RateMatchError::DuplicateIndex { index: 1 })
        );
        assert_eq!(Schedule::circular(3, 0, 0, &[0, 1, 2]).unwrap().tx_len(), 0);

        let win = circ.window(2..5).unwrap();
        assert_eq!(win.code_len(), 5);
        assert_eq!(win.tx_to_code(), &[2, 4, 0]);
        #[allow(clippy::reversed_empty_ranges)]
        let bad_win = circ.window(4..2);
        assert_eq!(
            bad_win,
            Err(RateMatchError::InvalidWindow {
                start: 4,
                end: 2,
                len: 7,
            })
        );

        let a = Schedule::from_indices(4, &[3, 1, 3]).unwrap();
        let b = Schedule::from_indices(3, &[2, 0, 2, 1]).unwrap();
        let ab = a.then(&b).unwrap();
        assert_eq!(ab.code_len(), 4);
        assert_eq!(ab.tx_to_code(), &[3, 3, 3, 1]);
        let c = Schedule::identity(5).unwrap();
        assert_eq!(
            a.then(&c),
            Err(RateMatchError::LengthMismatch {
                expected: 3,
                got: 5,
            })
        );
    }

    #[test]
    #[should_panic(expected = "Schedule::fibre: code coordinate 3 out of range for code_len 3")]
    fn fibre_panics_out_of_range() {
        let s = Schedule::identity(3).unwrap();
        let _ = s.fibre(3);
    }

    #[test]
    #[should_panic(
        expected = "Schedule::multiplicity: code coordinate 0 out of range for code_len 0"
    )]
    fn multiplicity_panics_out_of_range() {
        let s = Schedule::identity(0).unwrap();
        let _ = s.multiplicity(0);
    }
}
