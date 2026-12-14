use super::Schedule;
use super::map::mark_distinct_indices;
use crate::RateMatchError;
use crate::layout::{self, Bitset};
use alloc::vec::Vec;

/// Mother-domain coordinate shortening annotation `S` within `0..code_len`.
///
/// Shortened coordinates are known fixed-symbol positions omitted from
/// transmission. `Shortening` stores canonical ascending indices alongside a
/// compact `u64` bitmask for `O(1)` membership queries while remaining
/// decoupled from [`Schedule`] until [`Shortening::bind`] validates
/// compatibility and disjointness.
#[derive(Debug, PartialEq, Eq)]
pub struct Shortening {
    code_len: u32,
    indices: Vec<u32>,
    mask: Vec<u64>,
}

/// Classification of a mother-codeword coordinate under a bound schedule and
/// shortening annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coordinate {
    /// Coordinate appears at least once in the transmitted schedule.
    Transmitted,
    /// Coordinate is omitted from transmission and not shortened.
    Punctured,
    /// Coordinate is marked as shortened and omitted from transmission.
    Shortened,
}

/// Verified pairing of a [`Schedule`] with a compatible [`Shortening`]
/// annotation on the same mother-domain length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundSchedule<'a> {
    schedule: &'a Schedule,
    shortening: &'a Shortening,
}

impl Shortening {
    /// Constructs a canonical [`Shortening`] set of mother coordinates in
    /// `0..code_len`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if `code_len` or bitset storage
    ///   exceeds compact layout limits.
    /// - [`RateMatchError::IndexOutOfRange`] or [`RateMatchError::DuplicateIndex`]
    ///   encountered during left-to-right validation of `indices`.
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn new(code_len: usize, indices: &[u32]) -> Result<Self, RateMatchError> {
        let code_len_u32 = layout::validate_compact_len(code_len)?;
        let mut bitset = Bitset::try_new(code_len)?;
        mark_distinct_indices(&mut bitset, code_len, indices)?;
        let sorted_indices = bitset.collect_indices()?;
        let mask = bitset.into_words();
        Ok(Self {
            code_len: code_len_u32,
            indices: sorted_indices,
            mask,
        })
    }

    /// Returns the mother-codeword domain length `N`.
    #[inline]
    #[must_use]
    pub fn code_len(&self) -> usize {
        self.code_len as usize
    }

    /// Returns the number of shortened coordinates `|S|`.
    #[inline]
    #[must_use]
    pub fn count(&self) -> usize {
        self.indices.len()
    }

    /// Returns `true` if no coordinates are shortened.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Returns the canonical strictly ascending slice of shortened mother
    /// coordinates.
    #[inline]
    #[must_use]
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    /// Returns `true` if mother coordinate `code` is shortened.
    ///
    /// # Panics
    ///
    /// Panics if `code >= self.code_len()`.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn contains(&self, code: usize) -> bool {
        let bound = self.code_len();
        assert!(
            code < bound,
            "Shortening::contains: code coordinate {code} out of range for code_len {bound}"
        );
        let word = code >> 6;
        let bit = code & 63;
        ((self.mask[word] >> bit) & 1) != 0
    }

    /// Builds an injective [`Schedule`] selecting the ascending complement of
    /// non-shortened mother coordinates in `0..self.code_len()`.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::GeometryOverflow`] if the resulting schedule exceeds
    ///   [`Schedule`] CSR geometry limits (for example on 32-bit platforms
    ///   where a standalone bitset admits larger domains than `N + 1` `u32`
    ///   offsets).
    /// - [`RateMatchError::ReserveFailed`] if allocation fails.
    pub fn selection(&self) -> Result<Schedule, RateMatchError> {
        let n = self.code_len();
        let tx_len = n - self.count();
        layout::validate_schedule_geometry(n, tx_len)?;
        let mut tx = layout::checked_vec_with_capacity::<u32>(tx_len)?;
        for i in 0..self.code_len {
            if !self.contains(i as usize) {
                tx.push(i);
            }
        }
        Schedule::from_validated_tx(n, tx)
    }

    /// Validates compatibility between `self` and `schedule`, returning a
    /// [`BoundSchedule`] when both share the same mother length and no
    /// shortened coordinate appears in the transmitted schedule.
    ///
    /// # Errors
    ///
    /// - [`RateMatchError::LengthMismatch`] if
    ///   `self.code_len() != schedule.code_len()`.
    /// - [`RateMatchError::ShortenedTransmitted`] reporting the smallest
    ///   shortened mother coordinate with `schedule.multiplicity(s) > 0`.
    pub fn bind<'a>(&'a self, schedule: &'a Schedule) -> Result<BoundSchedule<'a>, RateMatchError> {
        if self.code_len() != schedule.code_len() {
            return Err(RateMatchError::LengthMismatch {
                expected: self.code_len(),
                got: schedule.code_len(),
            });
        }
        for &s in &self.indices {
            if schedule.multiplicity(s as usize) > 0 {
                return Err(RateMatchError::ShortenedTransmitted { index: s });
            }
        }
        Ok(BoundSchedule {
            schedule,
            shortening: self,
        })
    }
}

impl<'a> BoundSchedule<'a> {
    /// Returns the underlying transmitted [`Schedule`].
    #[inline]
    #[must_use]
    pub fn schedule(&self) -> &'a Schedule {
        self.schedule
    }

    /// Returns the bound [`Shortening`] annotation.
    #[inline]
    #[must_use]
    pub fn shortening(&self) -> &'a Shortening {
        self.shortening
    }

    /// Classifies mother coordinate `code` as [`Coordinate::Shortened`],
    /// [`Coordinate::Transmitted`], or [`Coordinate::Punctured`].
    ///
    /// # Panics
    ///
    /// Panics if `code >= self.schedule().code_len()`.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn classify(&self, code: usize) -> Coordinate {
        let bound = self.schedule.code_len();
        assert!(
            code < bound,
            "BoundSchedule::classify: code coordinate {code} out of range for code_len {bound}"
        );
        if self.shortening.contains(code) {
            Coordinate::Shortened
        } else if self.schedule.multiplicity(code) > 0 {
            Coordinate::Transmitted
        } else {
            Coordinate::Punctured
        }
    }

    /// Returns the number of punctured mother coordinates (omitted from
    /// transmission and not shortened).
    #[inline]
    #[must_use]
    pub fn punctured_count(&self) -> usize {
        self.schedule.omitted_count() - self.shortening.count()
    }

    /// Returns the number of shortened mother coordinates.
    #[inline]
    #[must_use]
    pub fn shortened_count(&self) -> usize {
        self.shortening.count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_equality_word_boundaries_and_selection() {
        let a = Shortening::new(10, &[7, 1, 4]).unwrap();
        let b = Shortening::new(10, &[1, 4, 7]).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.code_len(), 10);
        assert_eq!(a.count(), 3);
        assert!(!a.is_empty());
        assert_eq!(a.indices(), &[1, 4, 7]);
        assert!(a.contains(4));
        assert!(!a.contains(5));

        let empty = Shortening::new(0, &[]).unwrap();
        assert!(empty.is_empty());
        assert_eq!(empty.selection().unwrap(), Schedule::identity(0).unwrap());

        for n in [1usize, 63, 64, 65, 127, 128, 129] {
            let mut s_indices = [0u32; 2];
            s_indices[1] = u32::try_from(n - 1).unwrap();
            let count = if n == 1 { 1 } else { 2 };
            let sh = Shortening::new(n, &s_indices[..count]).unwrap();
            let sel = sh.selection().unwrap();
            let bound = sh.bind(&sel).unwrap();
            assert_eq!(bound.punctured_count(), 0);
            assert_eq!(bound.shortened_count(), count);
        }

        let boundary = Shortening::new(70, &[64, 63]).unwrap();
        assert_eq!(boundary.indices(), &[63, 64]);
        assert!(boundary.contains(63));
        assert!(boundary.contains(64));
        assert!(!boundary.contains(62));
        assert!(!boundary.contains(65));

        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            Shortening::new(usize::MAX, &[]),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: 1,
            })
        );
        assert_eq!(
            Shortening::new(4, &[1, 1, 9]),
            Err(RateMatchError::DuplicateIndex { index: 1 })
        );
        assert_eq!(
            Shortening::new(4, &[1, 9, 1]),
            Err(RateMatchError::IndexOutOfRange {
                position: 1,
                index: 9,
                bound: 4,
            })
        );
    }

    #[test]
    fn bind_classify_counts_and_smallest_violation() {
        let sched = Schedule::from_indices(6, &[4, 1, 4]).unwrap();
        let sh = Shortening::new(6, &[5, 2]).unwrap();
        let bound = sh.bind(&sched).unwrap();
        assert_eq!(bound.schedule(), &sched);
        assert_eq!(bound.shortening(), &sh);
        assert_eq!(bound.shortened_count(), 2);
        assert_eq!(bound.punctured_count(), 2);
        assert_eq!(bound.classify(0), Coordinate::Punctured);
        assert_eq!(bound.classify(1), Coordinate::Transmitted);
        assert_eq!(bound.classify(2), Coordinate::Shortened);
        assert_eq!(bound.classify(3), Coordinate::Punctured);
        assert_eq!(bound.classify(4), Coordinate::Transmitted);
        assert_eq!(bound.classify(5), Coordinate::Shortened);

        let bad = Shortening::new(6, &[4, 1]).unwrap();
        assert_eq!(
            bad.bind(&sched),
            Err(RateMatchError::ShortenedTransmitted { index: 1 })
        );

        let wrong_len = Shortening::new(5, &[]).unwrap();
        assert_eq!(
            wrong_len.bind(&sched),
            Err(RateMatchError::LengthMismatch {
                expected: 5,
                got: 6,
            })
        );
    }

    #[test]
    #[should_panic(
        expected = "Shortening::contains: code coordinate 4 out of range for code_len 4"
    )]
    fn contains_panics_out_of_range() {
        let sh = Shortening::new(4, &[0]).unwrap();
        let _ = sh.contains(4);
    }

    #[test]
    #[should_panic(
        expected = "BoundSchedule::classify: code coordinate 4 out of range for code_len 4"
    )]
    fn classify_panics_out_of_range() {
        let sched = Schedule::drop(4, &[0]).unwrap();
        let sh = Shortening::new(4, &[0]).unwrap();
        let bound = sh.bind(&sched).unwrap();
        let _ = bound.classify(4);
    }
}
