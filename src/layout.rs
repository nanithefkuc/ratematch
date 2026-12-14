//! Compact `u32` geometry validation, fallible allocation helpers, and internal bitset.

use crate::RateMatchError;
use alloc::vec::Vec;
use core::mem::size_of;

#[inline]
pub(crate) fn validate_compact_len(len: usize) -> Result<u32, RateMatchError> {
    u32::try_from(len).map_err(|_| RateMatchError::GeometryOverflow {
        count: len,
        factor: 1,
    })
}

#[inline]
pub(crate) fn validate_vec_layout<T>(len: usize) -> Result<usize, RateMatchError> {
    let elem_size = size_of::<T>();
    let bytes = len
        .checked_mul(elem_size)
        .ok_or(RateMatchError::GeometryOverflow {
            count: len,
            factor: elem_size,
        })?;
    if bytes > isize::MAX as usize {
        return Err(RateMatchError::GeometryOverflow {
            count: len,
            factor: elem_size,
        });
    }
    Ok(bytes)
}

#[inline]
pub(crate) fn validate_schedule_geometry(
    code_len: usize,
    tx_len: usize,
) -> Result<(u32, u32), RateMatchError> {
    let n = validate_compact_len(code_len)?;
    let m = validate_compact_len(tx_len)?;
    let offsets_len = code_len
        .checked_add(1)
        .ok_or(RateMatchError::GeometryOverflow {
            count: code_len,
            factor: 1,
        })?;
    validate_vec_layout::<u32>(offsets_len)?;
    validate_vec_layout::<u32>(tx_len)?;
    Ok((n, m))
}

#[inline]
pub(crate) fn checked_vec_with_capacity<T>(len: usize) -> Result<Vec<T>, RateMatchError> {
    let bytes = validate_vec_layout::<T>(len)?;
    let mut vec = Vec::new();
    if len > 0 {
        vec.try_reserve_exact(len)
            .map_err(|_| RateMatchError::ReserveFailed { bytes })?;
    }
    Ok(vec)
}

#[inline]
pub(crate) fn try_zeroed_u32(len: usize) -> Result<Vec<u32>, RateMatchError> {
    let mut vec = checked_vec_with_capacity::<u32>(len)?;
    vec.resize(len, 0);
    Ok(vec)
}

#[inline]
pub(crate) fn try_filled_u32(len: usize, value: u32) -> Result<Vec<u32>, RateMatchError> {
    let mut vec = checked_vec_with_capacity::<u32>(len)?;
    vec.resize(len, value);
    Ok(vec)
}

#[inline]
pub(crate) fn try_zeroed_u64(len: usize) -> Result<Vec<u64>, RateMatchError> {
    let mut vec = checked_vec_with_capacity::<u64>(len)?;
    vec.resize(len, 0);
    Ok(vec)
}

#[inline]
pub(crate) fn try_copy_u32(src: &[u32]) -> Result<Vec<u32>, RateMatchError> {
    let mut vec = checked_vec_with_capacity::<u32>(src.len())?;
    vec.extend_from_slice(src);
    Ok(vec)
}

/// Compact bitset backed by `u64` words. Unused high bits in the final word are
/// always zero.
pub(crate) struct Bitset {
    words: Vec<u64>,
    count: usize,
}

impl Bitset {
    pub(crate) fn try_new(bit_len: usize) -> Result<Self, RateMatchError> {
        let word_len = bit_len.div_ceil(64);
        let words = try_zeroed_u64(word_len)?;
        Ok(Self { words, count: 0 })
    }

    #[inline]
    pub(crate) fn contains(&self, idx: usize) -> bool {
        let word = idx >> 6;
        let bit = idx & 63;
        ((self.words[word] >> bit) & 1) != 0
    }

    #[inline]
    pub(crate) fn insert(&mut self, idx: usize) -> bool {
        let word = idx >> 6;
        let mask = 1u64 << (idx & 63);
        let slot = &mut self.words[word];
        if (*slot & mask) != 0 {
            false
        } else {
            *slot |= mask;
            self.count += 1;
            true
        }
    }

    #[inline]
    pub(crate) const fn len(&self) -> usize {
        self.count
    }

    pub(crate) fn collect_indices(&self) -> Result<Vec<u32>, RateMatchError> {
        let mut out = checked_vec_with_capacity::<u32>(self.count)?;
        for (word_idx, &w) in self.words.iter().enumerate() {
            let mut word = w;
            let base = word_idx * 64;
            while word != 0 {
                let bit = word.trailing_zeros() as usize;
                #[allow(clippy::cast_possible_truncation)]
                out.push((base + bit) as u32);
                word &= word - 1;
            }
        }
        Ok(out)
    }

    #[inline]
    pub(crate) fn into_words(self) -> Vec<u64> {
        self.words
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn schedule_geometry_boundaries_64bit() {
        assert_eq!(
            validate_schedule_geometry(u32::MAX as usize, u32::MAX as usize),
            Ok((u32::MAX, u32::MAX))
        );
        assert_eq!(
            validate_schedule_geometry((u32::MAX as usize) + 1, 0),
            Err(RateMatchError::GeometryOverflow {
                count: (u32::MAX as usize) + 1,
                factor: 1,
            })
        );
        assert_eq!(
            validate_schedule_geometry(0, (u32::MAX as usize) + 1),
            Err(RateMatchError::GeometryOverflow {
                count: (u32::MAX as usize) + 1,
                factor: 1,
            })
        );
    }

    #[cfg(target_pointer_width = "32")]
    #[test]
    fn schedule_geometry_boundaries_32bit() {
        let max_m = (isize::MAX as usize) / size_of::<u32>();
        let max_n = max_m - 1;
        assert_eq!(
            validate_schedule_geometry(max_n, max_m),
            Ok((max_n as u32, max_m as u32))
        );
        assert_eq!(
            validate_schedule_geometry(max_n + 1, 0),
            Err(RateMatchError::GeometryOverflow {
                count: max_m + 1,
                factor: size_of::<u32>(),
            })
        );
        assert_eq!(
            validate_schedule_geometry(0, max_m + 1),
            Err(RateMatchError::GeometryOverflow {
                count: max_m + 1,
                factor: size_of::<u32>(),
            })
        );
        // Standalone bitset mask for u32::MAX fits within 32-bit isize::MAX.
        let max_words = (u32::MAX as usize).div_ceil(64);
        assert!(validate_vec_layout::<u64>(max_words).is_ok());
    }

    #[test]
    fn checked_vec_layout_rejects_oversized_factor() {
        let too_many = (isize::MAX as usize) / size_of::<u32>() + 1;
        assert_eq!(
            validate_vec_layout::<u32>(too_many),
            Err(RateMatchError::GeometryOverflow {
                count: too_many,
                factor: size_of::<u32>(),
            })
        );
        assert_eq!(
            validate_vec_layout::<u32>(usize::MAX),
            Err(RateMatchError::GeometryOverflow {
                count: usize::MAX,
                factor: size_of::<u32>(),
            })
        );
        assert!(matches!(
            checked_vec_with_capacity::<u32>(too_many),
            Err(RateMatchError::GeometryOverflow { .. })
        ));
    }

    #[test]
    fn bitset_word_boundaries_and_order() {
        let mut bs = Bitset::try_new(130).expect("small bitset");
        assert!(bs.insert(129));
        assert!(bs.insert(64));
        assert!(bs.insert(63));
        assert!(bs.insert(0));
        assert!(!bs.insert(64));
        assert_eq!(bs.len(), 4);
        assert!(bs.contains(0));
        assert!(bs.contains(63));
        assert!(bs.contains(64));
        assert!(bs.contains(129));
        assert!(!bs.contains(62));
        assert_eq!(bs.collect_indices().unwrap(), [0, 63, 64, 129]);
        assert_eq!(bs.into_words().len(), 3);
    }
}
