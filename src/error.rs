//! Error types for schedule construction, composition, inversion, and binding.

use core::error::Error;
use core::fmt;

/// Errors returned during fallible schedule, interleaver, or shortening
/// construction and binding.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RateMatchError {
    /// Requested count or `count * factor` exceeds compact `u32` indexing or
    /// platform slice/allocation layout limits.
    GeometryOverflow {
        /// Primary operand or element count.
        count: usize,
        /// Multiplier (`1` for index bounds, `copies` for repetition overflow,
        /// or element size in bytes for layout limits).
        factor: usize,
    },
    /// The global allocator rejected an exact capacity reservation.
    ReserveFailed {
        /// Requested allocation size in bytes.
        bytes: usize,
    },
    /// An input coordinate index exceeds its permitted upper bound.
    IndexOutOfRange {
        /// Position within the caller's slice where the invalid index appeared.
        position: usize,
        /// Out-of-range coordinate value.
        index: u32,
        /// Exclusive upper bound (`0..bound`).
        bound: usize,
    },
    /// A set-valued or injective selection input contains a repeated index.
    DuplicateIndex {
        /// The duplicated coordinate index.
        index: u32,
    },
    /// An input or generated mapping is not a permutation.
    NotPermutation {
        /// A repeated image coordinate witnessing non-bijectivity.
        index: u32,
    },
    /// A block or column interleaver received zero columns or an empty ordering slice.
    ZeroColumns,
    /// Contiguous sub-block interleaving length is not divisible by block count.
    UnevenSubblocks {
        /// Total length to interleave.
        len: usize,
        /// Number of blocks in the ordering table.
        blocks: usize,
    },
    /// Circular buffer physical start offset is out of range.
    InvalidStart {
        /// Requested physical starting offset.
        start: usize,
        /// Mother buffer length.
        len: usize,
    },
    /// Non-empty circular selection has zero eligible (non-skipped) coordinates.
    NoEligibleCoordinate,
    /// Transmitted window range is reversed or exceeds `tx_len`.
    InvalidWindow {
        /// Window start offset.
        start: usize,
        /// Window exclusive end offset.
        end: usize,
        /// Source schedule transmission length.
        len: usize,
    },
    /// Length required to be a positive power of two was zero or non-power-of-two.
    NotPowerOfTwo {
        /// Provided length.
        len: usize,
    },
    /// Domain lengths required to match differed.
    LengthMismatch {
        /// Expected domain length.
        expected: usize,
        /// Actual domain length supplied.
        got: usize,
    },
    /// Inversion requested on a schedule that is not a bijection.
    NotBijective,
    /// A coordinate marked as shortened appears in the transmitted schedule.
    ShortenedTransmitted {
        /// Smallest offending mother coordinate present in both sets.
        index: u32,
    },
}

impl fmt::Display for RateMatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GeometryOverflow { count, factor } => write!(
                f,
                "geometry overflow for count {count} with factor {factor}"
            ),
            Self::ReserveFailed { bytes } => {
                write!(f, "failed to reserve {bytes} bytes")
            }
            Self::IndexOutOfRange {
                position,
                index,
                bound,
            } => write!(
                f,
                "index {index} at position {position} out of range for bound {bound}"
            ),
            Self::DuplicateIndex { index } => {
                write!(f, "duplicate coordinate index {index}")
            }
            Self::NotPermutation { index } => {
                write!(f, "mapping is not a permutation (repeated image {index})")
            }
            Self::ZeroColumns => write!(f, "column or block count must be nonzero"),
            Self::UnevenSubblocks { len, blocks } => {
                write!(f, "length {len} is not divisible by {blocks} sub-blocks")
            }
            Self::InvalidStart { start, len } => {
                write!(f, "invalid circular start {start} for buffer length {len}")
            }
            Self::NoEligibleCoordinate => {
                write!(
                    f,
                    "no eligible coordinates remain for nonempty circular selection"
                )
            }
            Self::InvalidWindow { start, end, len } => {
                write!(f, "invalid window {start}..{end} for tx length {len}")
            }
            Self::NotPowerOfTwo { len } => {
                write!(f, "length {len} is not a positive power of two")
            }
            Self::LengthMismatch { expected, got } => {
                write!(f, "domain length mismatch: expected {expected}, got {got}")
            }
            Self::NotBijective => write!(f, "schedule is not bijective"),
            Self::ShortenedTransmitted { index } => {
                write!(f, "shortened mother coordinate {index} is transmitted")
            }
        }
    }
}

impl Error for RateMatchError {}
