use core::error::Error;
use core::fmt::{Debug, Display};
use core::ops::Range;
use ratematch::RateMatchError;
use ratematch::interleave::{
    Padding, bit_reversal, permuted_columns, qpp, rectangular, subblocks, triangular,
};
use ratematch::schedule::{BoundSchedule, Coordinate, Schedule, Shortening};

struct NonCopyObs(i32);
struct NonCopyAcc(i32);

fn assert_error_traits<T: Clone + Debug + PartialEq + Eq + Display + Error>() {}
fn assert_eq_debug_traits<T: Debug + PartialEq + Eq>() {}
fn assert_copy_eq_debug_traits<T: Clone + Copy + Debug + PartialEq + Eq>() {}

fn assert_bound_schedule_surface<'a>(bound: BoundSchedule<'a>) -> Coordinate {
    let f_schedule: fn(&BoundSchedule<'a>) -> &'a Schedule = BoundSchedule::schedule;
    let f_shortening: fn(&BoundSchedule<'a>) -> &'a Shortening = BoundSchedule::shortening;
    let f_classify: fn(&BoundSchedule<'a>, usize) -> Coordinate = BoundSchedule::classify;
    let f_punctured: fn(&BoundSchedule<'a>) -> usize = BoundSchedule::punctured_count;
    let f_shortened: fn(&BoundSchedule<'a>) -> usize = BoundSchedule::shortened_count;

    let sched = f_schedule(&bound);
    let sh = f_shortening(&bound);
    assert_eq!(sched.code_len(), sh.code_len());
    assert_eq!(f_punctured(&bound), 1);
    assert_eq!(f_shortened(&bound), 1);

    #[allow(clippy::needless_match)]
    match f_classify(&bound, 0) {
        Coordinate::Transmitted => Coordinate::Transmitted,
        Coordinate::Punctured => Coordinate::Punctured,
        Coordinate::Shortened => Coordinate::Shortened,
    }
}

#[test]
fn canonical_type_trait_and_signature_surface() {
    assert_error_traits::<RateMatchError>();
    assert_eq_debug_traits::<Schedule>();
    assert_eq_debug_traits::<Shortening>();
    assert_copy_eq_debug_traits::<BoundSchedule<'_>>();
    assert_copy_eq_debug_traits::<Coordinate>();
    assert_copy_eq_debug_traits::<Padding>();

    // Schedule constructors and combinators.
    let _: fn(usize, &[u32]) -> Result<Schedule, RateMatchError> = Schedule::from_indices;
    let _: fn(usize) -> Result<Schedule, RateMatchError> = Schedule::identity;
    let _: fn(usize, &[u32]) -> Result<Schedule, RateMatchError> = Schedule::keep;
    let _: fn(usize, &[u32]) -> Result<Schedule, RateMatchError> = Schedule::drop;
    let _: fn(&[u32]) -> Result<Schedule, RateMatchError> = Schedule::permutation;
    let _: fn(usize, usize) -> Result<Schedule, RateMatchError> = Schedule::repeat;
    let _: fn(usize, usize, usize, &[u32]) -> Result<Schedule, RateMatchError> = Schedule::circular;
    let _: fn(&Schedule, Range<usize>) -> Result<Schedule, RateMatchError> = Schedule::window;
    let _: fn(&Schedule, &Schedule) -> Result<Schedule, RateMatchError> = Schedule::then;
    let _: fn(&Schedule) -> Result<Schedule, RateMatchError> = Schedule::inverse;

    // Schedule queries.
    let _: fn(&Schedule) -> usize = Schedule::code_len;
    let _: fn(&Schedule) -> usize = Schedule::tx_len;
    let _: fn(&Schedule) -> &[u32] = Schedule::tx_to_code;
    let _: fn(&Schedule, usize) -> &[u32] = Schedule::fibre;
    let _: fn(&Schedule, usize) -> usize = Schedule::multiplicity;
    let _: fn(&Schedule) -> usize = Schedule::transmitted_count;
    let _: fn(&Schedule) -> usize = Schedule::omitted_count;
    let _: fn(&Schedule) -> usize = Schedule::max_multiplicity;
    let _: fn(&Schedule) -> bool = Schedule::is_injective;
    let _: fn(&Schedule) -> bool = Schedule::is_surjective;
    let _: fn(&Schedule) -> bool = Schedule::is_bijective;

    // Schedule transfers (both Copy and non-Copy accumulator paths).
    type InitFn = fn(usize) -> NonCopyAcc;
    type UpdateFn = fn(&mut NonCopyAcc, &NonCopyObs);
    type RowUpdateFn = fn(&mut [NonCopyAcc], &[NonCopyObs]);

    let _: fn(&Schedule, &[u32], &mut [u32]) = Schedule::gather_into::<u32>;
    let _: fn(&Schedule, &[u32], usize, &mut [u32]) = Schedule::gather_rows_into::<u32>;
    let _: fn(&Schedule, &[u32], u32, &mut [u32]) = Schedule::scatter_into::<u32>;
    let _: fn(&Schedule, &[u32], usize, &[u32], &mut [u32]) = Schedule::scatter_rows_into::<u32>;
    let _: fn(&Schedule, &[NonCopyObs], &mut [NonCopyAcc], InitFn, UpdateFn) =
        Schedule::fold_into::<NonCopyObs, NonCopyAcc, InitFn, UpdateFn>;
    let _: fn(&Schedule, &[NonCopyObs], &mut [NonCopyAcc], UpdateFn) =
        Schedule::accumulate_assign::<NonCopyObs, NonCopyAcc, UpdateFn>;
    let _: fn(&Schedule, &[NonCopyObs], usize, &mut [NonCopyAcc], RowUpdateFn) =
        Schedule::accumulate_rows_assign::<NonCopyObs, NonCopyAcc, RowUpdateFn>;

    // Shortening and binding signatures.
    let _: fn(usize, &[u32]) -> Result<Shortening, RateMatchError> = Shortening::new;
    let _: fn(&Shortening) -> usize = Shortening::code_len;
    let _: fn(&Shortening) -> usize = Shortening::count;
    let _: fn(&Shortening) -> bool = Shortening::is_empty;
    let _: fn(&Shortening) -> &[u32] = Shortening::indices;
    let _: fn(&Shortening, usize) -> bool = Shortening::contains;
    let _: fn(&Shortening) -> Result<Schedule, RateMatchError> = Shortening::selection;
    let _: for<'a> fn(&'a Shortening, &'a Schedule) -> Result<BoundSchedule<'a>, RateMatchError> =
        Shortening::bind;

    // Interleaver signatures.
    let _: fn(usize, usize, Padding) -> Result<Schedule, RateMatchError> = rectangular;
    let _: fn(usize, &[u32], Padding) -> Result<Schedule, RateMatchError> = permuted_columns;
    let _: fn(usize, &[u32]) -> Result<Schedule, RateMatchError> = subblocks;
    let _: fn(usize) -> Result<Schedule, RateMatchError> = triangular;
    let _: fn(usize) -> Result<Schedule, RateMatchError> = bit_reversal;
    let _: fn(usize, u32, u32) -> Result<Schedule, RateMatchError> = qpp;
}

#[test]
fn canonical_methods_and_variants_execute() {
    let from_idx = Schedule::from_indices(4, &[2, 0, 2]).unwrap();
    let id4 = Schedule::identity(4).unwrap();
    let kept = Schedule::keep(4, &[3, 1]).unwrap();
    let dropped = Schedule::drop(4, &[0, 2]).unwrap();
    let perm = Schedule::permutation(&[1, 0, 3, 2]).unwrap();
    let rep = Schedule::repeat(2, 2).unwrap();
    let circ = Schedule::circular(4, 1, 3, &[0]).unwrap();
    let win = circ.window(0..2).unwrap();
    let composed = perm.then(&id4).unwrap();
    let inv = perm.inverse().unwrap();

    assert_eq!(from_idx.code_len(), 4);
    assert_eq!(from_idx.tx_len(), 3);
    assert_eq!(from_idx.tx_to_code(), &[2, 0, 2]);
    assert_eq!(from_idx.fibre(2), &[0, 2]);
    assert_eq!(from_idx.multiplicity(2), 2);
    assert_eq!(from_idx.transmitted_count(), 2);
    assert_eq!(from_idx.omitted_count(), 2);
    assert_eq!(from_idx.max_multiplicity(), 2);
    assert!(!from_idx.is_injective());
    assert!(!from_idx.is_surjective());
    assert!(!from_idx.is_bijective());
    assert_eq!(kept.code_len(), dropped.code_len());
    assert_eq!(rep.tx_len(), win.tx_len() + 2);
    assert_eq!(composed, inv);

    let mut gathered = [0u32; 2];
    let mut scattered = [0u32; 4];
    kept.gather_into(&[10, 20, 30, 40], &mut gathered);
    kept.scatter_into(&gathered, 99, &mut scattered);
    assert_eq!(scattered, [99, 20, 99, 40]);

    let mut gathered_rows = [0u32; 4];
    let mut scattered_rows = [0u32; 8];
    kept.gather_rows_into(&[1, 2, 3, 4, 5, 6, 7, 8], 2, &mut gathered_rows);
    kept.scatter_rows_into(&gathered_rows, 2, &[0, 0], &mut scattered_rows);
    assert_eq!(scattered_rows, [0, 0, 3, 4, 0, 0, 7, 8]);

    let rx = [NonCopyObs(5), NonCopyObs(7)];
    let mut folded = [NonCopyAcc(0), NonCopyAcc(0), NonCopyAcc(0), NonCopyAcc(0)];
    kept.fold_into(
        &rx,
        &mut folded,
        |i| NonCopyAcc(i32::try_from(i).unwrap()),
        |acc, obs| acc.0 += obs.0,
    );
    kept.accumulate_assign(&rx, &mut folded, |acc, obs| acc.0 += obs.0);
    kept.accumulate_rows_assign(&rx, 1, &mut folded, |dst, src| dst[0].0 += src[0].0);
    assert_eq!(folded[1].0, 22);
    assert_eq!(folded[3].0, 18);

    // Shortening, BoundSchedule, Coordinate.
    let sched = Schedule::from_indices(3, &[2, 2]).unwrap();
    let sh = Shortening::new(3, &[0]).unwrap();
    assert_eq!(sh.code_len(), 3);
    assert_eq!(sh.count(), 1);
    assert!(!sh.is_empty());
    assert_eq!(sh.indices(), &[0]);
    assert!(sh.contains(0));
    assert_eq!(sh.selection().unwrap().tx_to_code(), &[1, 2]);
    let bound = sh.bind(&sched).unwrap();
    assert_eq!(assert_bound_schedule_surface(bound), Coordinate::Shortened);
    assert_eq!(bound.classify(1), Coordinate::Punctured);
    assert_eq!(bound.classify(2), Coordinate::Transmitted);

    // Interleavers & Padding.
    for padding in [Padding::Leading, Padding::Trailing] {
        let label = match padding {
            Padding::Leading => "leading",
            Padding::Trailing => "trailing",
        };
        assert!(!label.is_empty());
        assert!(rectangular(4, 2, padding).unwrap().is_bijective());
        assert!(
            permuted_columns(4, &[1, 0], padding)
                .unwrap()
                .is_bijective()
        );
    }
    assert!(subblocks(4, &[1, 0]).unwrap().is_bijective());
    assert!(triangular(4).unwrap().is_bijective());
    assert!(bit_reversal(4).unwrap().is_bijective());
    assert!(qpp(4, 1, 2).unwrap().is_bijective());

    // All RateMatchError variants.
    let variants = [
        RateMatchError::GeometryOverflow {
            count: 1,
            factor: 2,
        },
        RateMatchError::ReserveFailed { bytes: 8 },
        RateMatchError::IndexOutOfRange {
            position: 0,
            index: 3,
            bound: 2,
        },
        RateMatchError::DuplicateIndex { index: 1 },
        RateMatchError::NotPermutation { index: 2 },
        RateMatchError::ZeroColumns,
        RateMatchError::UnevenSubblocks { len: 5, blocks: 2 },
        RateMatchError::InvalidStart { start: 3, len: 2 },
        RateMatchError::NoEligibleCoordinate,
        RateMatchError::InvalidWindow {
            start: 2,
            end: 1,
            len: 3,
        },
        RateMatchError::NotPowerOfTwo { len: 3 },
        RateMatchError::LengthMismatch {
            expected: 3,
            got: 4,
        },
        RateMatchError::NotBijective,
        RateMatchError::ShortenedTransmitted { index: 0 },
    ];

    for err in &variants {
        assert!(!err.to_string().is_empty());
        assert!(err.source().is_none());
        match err.clone() {
            RateMatchError::GeometryOverflow { count, factor } => {
                let _: (usize, usize) = (count, factor);
            }
            RateMatchError::ReserveFailed { bytes } => {
                let _: usize = bytes;
            }
            RateMatchError::IndexOutOfRange {
                position,
                index,
                bound,
            } => {
                let _: (usize, u32, usize) = (position, index, bound);
            }
            RateMatchError::DuplicateIndex { index } => {
                let _: u32 = index;
            }
            RateMatchError::NotPermutation { index } => {
                let _: u32 = index;
            }
            RateMatchError::ZeroColumns => {}
            RateMatchError::UnevenSubblocks { len, blocks } => {
                let _: (usize, usize) = (len, blocks);
            }
            RateMatchError::InvalidStart { start, len } => {
                let _: (usize, usize) = (start, len);
            }
            RateMatchError::NoEligibleCoordinate => {}
            RateMatchError::InvalidWindow { start, end, len } => {
                let _: (usize, usize, usize) = (start, end, len);
            }
            RateMatchError::NotPowerOfTwo { len } => {
                let _: usize = len;
            }
            RateMatchError::LengthMismatch { expected, got } => {
                let _: (usize, usize) = (expected, got);
            }
            RateMatchError::NotBijective => {}
            RateMatchError::ShortenedTransmitted { index } => {
                let _: u32 = index;
            }
            _ => unreachable!(),
        }
    }
}
