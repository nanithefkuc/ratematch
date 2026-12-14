use core::cell::RefCell;
use ratematch::RateMatchError;
use ratematch::interleave::{
    Padding, bit_reversal, permuted_columns, qpp, rectangular, subblocks, triangular,
};
use ratematch::schedule::{Coordinate, Schedule, Shortening};

fn assert_wire_schedule(sched: &Schedule, expected_tx: &[u32], expected_fibres: &[&[u32]]) {
    assert_eq!(sched.code_len(), expected_fibres.len());
    assert_eq!(sched.tx_len(), expected_tx.len());
    assert_eq!(sched.tx_to_code(), expected_tx);
    for (i, &expected_fibre) in expected_fibres.iter().enumerate() {
        assert_eq!(sched.fibre(i), expected_fibre, "fibre({i}) mismatch");
        assert_eq!(
            sched.multiplicity(i),
            expected_fibre.len(),
            "multiplicity({i}) mismatch"
        );
    }
}

fn assert_bijection_wire(sched: &Schedule, expected_tx: &[u32], expected_inv: &[u32]) {
    assert_eq!(sched.code_len(), expected_tx.len());
    assert_eq!(sched.tx_len(), expected_tx.len());
    assert_eq!(expected_inv.len(), expected_tx.len());
    assert!(sched.is_bijective());
    assert_eq!(sched.tx_to_code(), expected_tx);
    for (i, &expected_pos) in expected_inv.iter().enumerate() {
        assert_eq!(sched.fibre(i), &[expected_pos], "fibre({i}) mismatch");
        assert_eq!(sched.multiplicity(i), 1, "multiplicity({i}) mismatch");
    }
}

#[test]
fn empty_singleton_identity_and_zero_length_omitted_domains() {
    let empty = Schedule::identity(0).unwrap();
    assert_wire_schedule(&empty, &[], &[]);
    assert_eq!(empty.transmitted_count(), 0);
    assert_eq!(empty.omitted_count(), 0);
    assert_eq!(empty.max_multiplicity(), 0);
    assert!(empty.is_bijective());

    let singleton = Schedule::identity(1).unwrap();
    assert_wire_schedule(&singleton, &[0], &[&[0]]);
    assert_eq!(singleton.transmitted_count(), 1);
    assert_eq!(singleton.omitted_count(), 0);
    assert_eq!(singleton.max_multiplicity(), 1);
    assert!(singleton.is_bijective());

    let id5 = Schedule::identity(5).unwrap();
    let id5_fibres: [&[u32]; 5] = [&[0], &[1], &[2], &[3], &[4]];
    assert_wire_schedule(&id5, &[0, 1, 2, 3, 4], &id5_fibres);
    assert_eq!(id5.transmitted_count(), 5);
    assert_eq!(id5.omitted_count(), 0);
    assert_eq!(id5.max_multiplicity(), 1);
    assert!(id5.is_bijective());

    let empty_fibres: [&[u32]; 5] = [&[], &[], &[], &[], &[]];
    let from_empty = Schedule::from_indices(5, &[]).unwrap();
    let keep_empty = Schedule::keep(5, &[]).unwrap();
    let drop_all = Schedule::drop(5, &[0, 1, 2, 3, 4]).unwrap();
    let drop_all_unsorted = Schedule::drop(5, &[3, 0, 4, 1, 2]).unwrap();

    for s in [&from_empty, &keep_empty, &drop_all, &drop_all_unsorted] {
        assert_wire_schedule(s, &[], &empty_fibres);
        assert_eq!(s.transmitted_count(), 0);
        assert_eq!(s.omitted_count(), 5);
        assert_eq!(s.max_multiplicity(), 0);
        assert!(s.is_injective());
        assert!(!s.is_surjective());
        assert!(!s.is_bijective());
    }
}

#[test]
fn nontrivial_injective_keep_and_drop_selections() {
    let kept = Schedule::keep(7, &[5, 1, 6, 3]).unwrap();
    let kept_fibres: [&[u32]; 7] = [&[], &[1], &[], &[3], &[], &[0], &[2]];
    assert_wire_schedule(&kept, &[5, 1, 6, 3], &kept_fibres);
    assert_eq!(kept.transmitted_count(), 4);
    assert_eq!(kept.omitted_count(), 3);
    assert_eq!(kept.max_multiplicity(), 1);
    assert!(kept.is_injective());
    assert!(!kept.is_surjective());
    assert!(!kept.is_bijective());

    // Unsorted complement of [1, 3, 5, 6] in 0..7.
    let dropped_complement = Schedule::drop(7, &[4, 0, 2]).unwrap();
    let kept_sorted = Schedule::keep(7, &[1, 3, 5, 6]).unwrap();
    let drop_fibres: [&[u32]; 7] = [&[], &[0], &[], &[1], &[], &[2], &[3]];
    assert_wire_schedule(&dropped_complement, &[1, 3, 5, 6], &drop_fibres);
    assert_eq!(dropped_complement, kept_sorted);
    assert_ne!(dropped_complement, kept);

    // Unsorted complement of [0, 2, 4] in 0..7.
    let dropped_kept_set = Schedule::drop(7, &[5, 1, 6, 3]).unwrap();
    assert_wire_schedule(
        &dropped_kept_set,
        &[0, 2, 4],
        &[&[0], &[], &[1], &[], &[2], &[], &[]],
    );
    assert_eq!(dropped_kept_set.transmitted_count(), 3);
    assert_eq!(dropped_kept_set.omitted_count(), 4);
    assert!(dropped_kept_set.is_injective());
}

#[test]
fn mixed_omission_and_repetition() {
    let s = Schedule::from_indices(5, &[3, 0, 3, 2]).unwrap();
    assert_wire_schedule(&s, &[3, 0, 3, 2], &[&[1], &[], &[3], &[0, 2], &[]]);
    assert_eq!(s.transmitted_count(), 3);
    assert_eq!(s.omitted_count(), 2);
    assert_eq!(s.max_multiplicity(), 2);
    assert!(!s.is_injective());
    assert!(!s.is_surjective());
    assert!(!s.is_bijective());
    assert_eq!(s.inverse(), Err(RateMatchError::NotBijective));
}

#[test]
fn non_self_inverse_permutation_and_empty_inverse() {
    let perm = Schedule::permutation(&[2, 4, 0, 1, 3]).unwrap();
    assert_bijection_wire(&perm, &[2, 4, 0, 1, 3], &[2, 3, 0, 4, 1]);

    let inv = perm.inverse().unwrap();
    assert_bijection_wire(&inv, &[2, 3, 0, 4, 1], &[2, 4, 0, 1, 3]);
    let id5 = Schedule::identity(5).unwrap();
    assert_ne!(perm, inv);
    assert_eq!(perm.then(&inv).unwrap(), id5);
    assert_eq!(inv.then(&perm).unwrap(), id5);
    assert_eq!(inv.inverse().unwrap(), perm);

    let empty = Schedule::identity(0).unwrap();
    let empty_inv = empty.inverse().unwrap();
    assert_wire_schedule(&empty_inv, &[], &[]);
    assert_eq!(empty_inv, empty);
}

#[test]
fn composition_with_repeated_and_partially_omitted_intermediate_coordinates() {
    let a = Schedule::from_indices(4, &[3, 1, 3]).unwrap();
    let b = Schedule::from_indices(3, &[2, 0, 2, 1]).unwrap();
    let c = a.then(&b).unwrap();
    assert_wire_schedule(&a, &[3, 1, 3], &[&[], &[1], &[], &[0, 2]]);
    assert_wire_schedule(&b, &[2, 0, 2, 1], &[&[1], &[3], &[0, 2]]);
    assert_wire_schedule(&c, &[3, 3, 3, 1], &[&[], &[3], &[], &[0, 1, 2]]);

    // Mother 3 has F_3^a = {0, 2}. Suppose `b` omits intermediate copy 0 while
    // retaining copy 2, omits all copies {3, 4} of mother 0, and retains 1:
    // O_c = {i : F_i^a subseteq O_b} = {0, 2}, NOT O_a union a(O_b) = {0, 2, 3}.
    let a2 = Schedule::from_indices(4, &[3, 1, 3, 0, 0]).unwrap();
    let b2 = Schedule::from_indices(5, &[2, 1, 2]).unwrap();
    let c2 = a2.then(&b2).unwrap();
    assert_wire_schedule(&a2, &[3, 1, 3, 0, 0], &[&[3, 4], &[1], &[], &[0, 2]]);
    assert_wire_schedule(&b2, &[2, 1, 2], &[&[], &[1], &[0, 2], &[], &[]]);
    assert_wire_schedule(&c2, &[3, 1, 3], &[&[], &[1], &[], &[0, 2]]);
    assert_eq!(c2.omitted_count(), 2);
    assert_eq!(c2.multiplicity(3), 2);
    assert_eq!(c2.multiplicity(0), 0);

    // Same `a2` followed by `b3` omitting all of {0, 1, 3, 4} (retaining only 2):
    // mother 1 is now omitted too, while mother 3 still survives via copy 2.
    let b3 = Schedule::from_indices(5, &[2, 2]).unwrap();
    let c3 = a2.then(&b3).unwrap();
    assert_wire_schedule(&c3, &[3, 3], &[&[], &[], &[], &[0, 1]]);
    assert_eq!(c3.omitted_count(), 3);
}

#[test]
fn circular_buffer_wrap_multi_cycle_zero_len_and_all_skipped() {
    let circ = Schedule::circular(7, 5, 8, &[1, 5]).unwrap();
    assert_wire_schedule(
        &circ,
        &[6, 0, 2, 3, 4, 6, 0, 2],
        &[&[1, 6], &[], &[2, 7], &[3], &[4], &[], &[0, 5]],
    );

    // Multi-cycle wrap (> 3 full cycles of eligible [2, 3, 1]).
    let multi = Schedule::circular(4, 2, 10, &[0]).unwrap();
    assert_wire_schedule(
        &multi,
        &[2, 3, 1, 2, 3, 1, 2, 3, 1, 2],
        &[&[], &[2, 5, 8], &[0, 3, 6, 9], &[1, 4, 7]],
    );

    // Zero output length with non-empty and empty domains.
    let zero_out = Schedule::circular(5, 3, 0, &[1, 3]).unwrap();
    assert_wire_schedule(&zero_out, &[], &[&[], &[], &[], &[], &[]]);

    let zero_domain = Schedule::circular(0, 0, 0, &[]).unwrap();
    assert_wire_schedule(&zero_domain, &[], &[]);

    // All-skipped empty output succeeds for len = 0 and errors for len > 0.
    let all_skipped = Schedule::circular(4, 2, 0, &[3, 1, 0, 2]).unwrap();
    assert_wire_schedule(&all_skipped, &[], &[&[], &[], &[], &[]]);
    assert_eq!(
        Schedule::circular(4, 2, 1, &[3, 1, 0, 2]),
        Err(RateMatchError::NoEligibleCoordinate)
    );
}

#[test]
fn rectangular_leading_trailing_exact_and_wide_columns() {
    let trailing_5_3 = rectangular(5, 3, Padding::Trailing).unwrap();
    assert_bijection_wire(&trailing_5_3, &[0, 3, 1, 4, 2], &[0, 2, 4, 1, 3]);

    let leading_5_3 = rectangular(5, 3, Padding::Leading).unwrap();
    assert_bijection_wire(&leading_5_3, &[2, 0, 3, 1, 4], &[1, 3, 0, 2, 4]);

    let exact_t = rectangular(6, 3, Padding::Trailing).unwrap();
    let exact_l = rectangular(6, 3, Padding::Leading).unwrap();
    assert_bijection_wire(&exact_t, &[0, 3, 1, 4, 2, 5], &[0, 2, 4, 1, 3, 5]);
    assert_eq!(exact_l, exact_t);

    for cols in [100usize, usize::MAX] {
        let wide_t = rectangular(4, cols, Padding::Trailing).unwrap();
        let wide_l = rectangular(4, cols, Padding::Leading).unwrap();
        assert_bijection_wire(&wide_t, &[0, 1, 2, 3], &[0, 1, 2, 3]);
        assert_bijection_wire(&wide_l, &[0, 1, 2, 3], &[0, 1, 2, 3]);
    }
}

#[test]
fn permuted_columns_discriminating_and_ragged_fixtures() {
    // Discriminating C > E fixture #1: [2, 0, 4, 1, 3]
    let disc1_t = permuted_columns(3, &[2, 0, 4, 1, 3], Padding::Trailing).unwrap();
    let disc1_l = permuted_columns(3, &[2, 0, 4, 1, 3], Padding::Leading).unwrap();
    assert_bijection_wire(&disc1_t, &[2, 0, 1], &[1, 2, 0]);
    assert_bijection_wire(&disc1_l, &[0, 2, 1], &[0, 2, 1]);

    // Discriminating C > E fixture #2: [4, 0, 3, 1, 2]
    let disc2_t = permuted_columns(3, &[4, 0, 3, 1, 2], Padding::Trailing).unwrap();
    let disc2_l = permuted_columns(3, &[4, 0, 3, 1, 2], Padding::Leading).unwrap();
    assert_bijection_wire(&disc2_t, &[0, 1, 2], &[0, 1, 2]);
    assert_bijection_wire(&disc2_l, &[2, 1, 0], &[2, 1, 0]);

    // Deceptive C > E fixture: [4, 2, 0, 3, 1] (Trailing and Leading agree, non-identity).
    let dec_t = permuted_columns(3, &[4, 2, 0, 3, 1], Padding::Trailing).unwrap();
    let dec_l = permuted_columns(3, &[4, 2, 0, 3, 1], Padding::Leading).unwrap();
    assert_bijection_wire(&dec_t, &[2, 0, 1], &[1, 2, 0]);
    assert_bijection_wire(&dec_l, &[2, 0, 1], &[1, 2, 0]);

    // Ragged E=10, C=4, order=[3, 1, 0, 2].
    let rag_t = permuted_columns(10, &[3, 1, 0, 2], Padding::Trailing).unwrap();
    let rag_l = permuted_columns(10, &[3, 1, 0, 2], Padding::Leading).unwrap();
    assert_bijection_wire(
        &rag_t,
        &[3, 7, 1, 5, 9, 0, 4, 8, 2, 6],
        &[5, 2, 8, 0, 6, 3, 9, 1, 7, 4],
    );
    assert_bijection_wire(
        &rag_l,
        &[1, 5, 9, 3, 7, 2, 6, 0, 4, 8],
        &[7, 0, 5, 3, 8, 1, 6, 4, 9, 2],
    );

    // Exact rectangle E=6, C=3, order=[2, 0, 1].
    let exact_t = permuted_columns(6, &[2, 0, 1], Padding::Trailing).unwrap();
    let exact_l = permuted_columns(6, &[2, 0, 1], Padding::Leading).unwrap();
    assert_bijection_wire(&exact_t, &[2, 5, 0, 3, 1, 4], &[2, 4, 0, 3, 5, 1]);
    assert_eq!(exact_l, exact_t);
}

#[test]
fn subblocks_contiguous_permutation() {
    let s = subblocks(12, &[2, 0, 1]).unwrap();
    assert_bijection_wire(
        &s,
        &[8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7],
        &[4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 3],
    );
}

#[test]
fn triangular_interleaving_boundary_fixtures() {
    let small_fixtures: &[(&[u32], &[u32])] = &[
        (&[], &[]),
        (&[0], &[0]),
        (&[0, 1], &[0, 1]),
        (&[0, 2, 1], &[0, 2, 1]),
        (&[0, 3, 1, 2], &[0, 2, 3, 1]),
        (&[0, 3, 1, 4, 2], &[0, 2, 4, 1, 3]),
        (&[0, 3, 5, 1, 4, 2], &[0, 3, 5, 1, 4, 2]),
        (&[0, 4, 1, 5, 2, 6, 3], &[0, 2, 4, 6, 1, 3, 5]),
        (&[0, 4, 7, 1, 5, 2, 6, 3], &[0, 3, 5, 7, 1, 4, 6, 2]),
    ];

    for (len, &(expected_tx, expected_inv)) in small_fixtures.iter().enumerate() {
        let sched = triangular(len).unwrap();
        assert_bijection_wire(&sched, expected_tx, expected_inv);
    }

    let t9 = triangular(9).unwrap();
    assert_bijection_wire(
        &t9,
        &[0, 4, 7, 1, 5, 8, 2, 6, 3],
        &[0, 3, 6, 8, 1, 4, 7, 2, 5],
    );

    let t10 = triangular(10).unwrap();
    assert_bijection_wire(
        &t10,
        &[0, 4, 7, 9, 1, 5, 8, 2, 6, 3],
        &[0, 4, 7, 9, 1, 5, 8, 2, 6, 3],
    );

    let t11 = triangular(11).unwrap();
    assert_bijection_wire(
        &t11,
        &[0, 5, 9, 1, 6, 10, 2, 7, 3, 8, 4],
        &[0, 3, 6, 8, 10, 1, 4, 7, 9, 2, 5],
    );
}

#[test]
fn bit_reversal_powers_of_two() {
    let fixtures: &[(usize, &[u32])] = &[
        (1, &[0]),
        (2, &[0, 1]),
        (4, &[0, 2, 1, 3]),
        (8, &[0, 4, 2, 6, 1, 5, 3, 7]),
    ];

    for &(len, expected) in fixtures {
        let sched = bit_reversal(len).unwrap();
        // Bit reversal is an involution: forward map equals inverse positions.
        assert_bijection_wire(&sched, expected, expected);
    }

    let s16 = bit_reversal(16).unwrap();
    let exp16 = &[0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];
    assert_bijection_wire(&s16, exp16, exp16);
}

#[test]
fn qpp_valid_and_invalid_fixtures_against_u128_formula() {
    const QPP_40_TX_CHUNKS: &[&[u32]] = &[
        &[0, 13, 6, 19, 12, 25, 18, 31, 24, 37, 30, 3, 36],
        &[9, 2, 15, 8, 21, 14, 27, 20, 33, 26, 39, 32, 5],
        &[38, 11, 4, 17, 10, 23, 16, 29, 22, 35, 28, 1, 34, 7],
    ];
    const QPP_40_INV_CHUNKS: &[&[u32]] = &[
        &[0, 37, 14, 11, 28, 25, 2, 39, 16, 13, 30, 27, 4],
        &[1, 18, 15, 32, 29, 6, 3, 20, 17, 34, 31, 8, 5],
        &[22, 19, 36, 33, 10, 7, 24, 21, 38, 35, 12, 9, 26, 23],
    ];
    let qpp40_tx: Vec<u32> = QPP_40_TX_CHUNKS
        .iter()
        .copied()
        .flatten()
        .copied()
        .collect();
    let qpp40_inv: Vec<u32> = QPP_40_INV_CHUNKS
        .iter()
        .copied()
        .flatten()
        .copied()
        .collect();

    let s40 = qpp(40, 3, 10).unwrap();
    assert_bijection_wire(&s40, &qpp40_tx, &qpp40_inv);
    for (j, &actual) in s40.tx_to_code().iter().enumerate() {
        let j_u128 = j as u128;
        let formula = ((3u128 * j_u128 + 10u128 * j_u128 * j_u128) % 40u128) as u32;
        assert_eq!(actual, formula, "qpp(40, 3, 10) at j={j}");
    }

    const QPP_64_TX_CHUNKS: &[&[u32]] = &[
        &[0, 23, 14, 37, 28, 51, 42, 1, 56, 15, 6, 29, 20],
        &[43, 34, 57, 48, 7, 62, 21, 12, 35, 26, 49, 40, 63],
        &[54, 13, 4, 27, 18, 41, 32, 55, 46, 5, 60, 19, 10],
        &[33, 24, 47, 38, 61, 52, 11, 2, 25, 16, 39, 30, 53],
        &[44, 3, 58, 17, 8, 31, 22, 45, 36, 59, 50, 9],
    ];
    const QPP_64_INV_CHUNKS: &[&[u32]] = &[
        &[0, 7, 46, 53, 28, 35, 10, 17, 56, 63, 38, 45, 20],
        &[27, 2, 9, 48, 55, 30, 37, 12, 19, 58, 1, 40, 47],
        &[22, 29, 4, 11, 50, 57, 32, 39, 14, 21, 60, 3, 42],
        &[49, 24, 31, 6, 13, 52, 59, 34, 41, 16, 23, 62, 5],
        &[44, 51, 26, 33, 8, 15, 54, 61, 36, 43, 18, 25],
    ];
    let qpp64_tx: Vec<u32> = QPP_64_TX_CHUNKS
        .iter()
        .copied()
        .flatten()
        .copied()
        .collect();
    let qpp64_inv: Vec<u32> = QPP_64_INV_CHUNKS
        .iter()
        .copied()
        .flatten()
        .copied()
        .collect();

    let s64 = qpp(64, 7, 16).unwrap();
    assert_bijection_wire(&s64, &qpp64_tx, &qpp64_inv);
    for (j, &actual) in s64.tx_to_code().iter().enumerate() {
        let j_u128 = j as u128;
        let formula = ((7u128 * j_u128 + 16u128 * j_u128 * j_u128) % 64u128) as u32;
        assert_eq!(actual, formula, "qpp(64, 7, 16) at j={j}");
    }

    assert_eq!(
        qpp(8, 1, 1),
        Err(RateMatchError::NotPermutation { index: 4 })
    );
    assert_eq!(
        qpp(4, 0, 0),
        Err(RateMatchError::NotPermutation { index: 0 })
    );
    assert_eq!(
        qpp(6, 1, 3),
        Err(RateMatchError::NotPermutation { index: 0 })
    );
    let id0 = Schedule::identity(0).unwrap();
    let id1 = Schedule::identity(1).unwrap();
    assert_eq!(qpp(0, 5, 7).unwrap(), id0);
    assert_eq!(qpp(1, 5, 7).unwrap(), id1);
}

#[test]
fn harq_multi_round_changing_omissions_repetition_and_shortening() {
    let sh = Shortening::new(8, &[6, 1]).unwrap();
    let r0 = Schedule::from_indices(8, &[0, 2, 3, 2, 4]).unwrap();
    let r1 = Schedule::from_indices(8, &[5, 0, 5, 4]).unwrap();
    let r2 = Schedule::from_indices(8, &[7, 3, 7]).unwrap();

    assert_wire_schedule(
        &r0,
        &[0, 2, 3, 2, 4],
        &[&[0], &[], &[1, 3], &[2], &[4], &[], &[], &[]],
    );
    assert_wire_schedule(
        &r1,
        &[5, 0, 5, 4],
        &[&[1], &[], &[], &[], &[3], &[0, 2], &[], &[]],
    );
    assert_wire_schedule(
        &r2,
        &[7, 3, 7],
        &[&[], &[], &[], &[1], &[], &[], &[], &[0, 2]],
    );

    let b0 = sh.bind(&r0).unwrap();
    assert_eq!(b0.shortened_count(), 2);
    assert_eq!(b0.punctured_count(), 2);
    assert_eq!(b0.classify(0), Coordinate::Transmitted);
    assert_eq!(b0.classify(1), Coordinate::Shortened);
    assert_eq!(b0.classify(2), Coordinate::Transmitted);
    assert_eq!(b0.classify(5), Coordinate::Punctured);
    assert_eq!(b0.classify(6), Coordinate::Shortened);
    assert_eq!(b0.classify(7), Coordinate::Punctured);

    let b1 = sh.bind(&r1).unwrap();
    assert_eq!(b1.shortened_count(), 2);
    assert_eq!(b1.punctured_count(), 3);
    assert_eq!(b1.classify(5), Coordinate::Transmitted);
    assert_eq!(b1.classify(2), Coordinate::Punctured);

    let b2 = sh.bind(&r2).unwrap();
    assert_eq!(b2.shortened_count(), 2);
    assert_eq!(b2.punctured_count(), 4);
    assert_eq!(b2.classify(7), Coordinate::Transmitted);
    assert_eq!(b2.classify(0), Coordinate::Punctured);

    let combined = Schedule::from_indices(8, &[0, 2, 3, 2, 4, 5, 0, 5, 4, 7, 3, 7]).unwrap();
    let combined_fibres: [&[u32]; 8] = [
        &[0, 6],
        &[],
        &[1, 3],
        &[2, 10],
        &[4, 8],
        &[5, 7],
        &[],
        &[9, 11],
    ];
    assert_wire_schedule(
        &combined,
        &[0, 2, 3, 2, 4, 5, 0, 5, 4, 7, 3, 7],
        &combined_fibres,
    );
    let b_all = sh.bind(&combined).unwrap();
    assert_eq!(b_all.punctured_count(), 0);
    assert_eq!(b_all.shortened_count(), 2);

    let obs0 = [11i32, 12, 13, 14, 15];
    let obs1 = [21i32, 22, 23, 24];
    let obs2 = [31i32, 32, 33];
    let obs_all = [11i32, 12, 13, 14, 15, 21, 22, 23, 24, 31, 32, 33];

    let mut seq = [1i32, 2, 3, 4, 5, 6, 7, 8];
    let mut comb = [1i32, 2, 3, 4, 5, 6, 7, 8];
    let step = |slot: &mut i32, &v: &i32| *slot = *slot * 100 + v;
    r0.accumulate_assign(&obs0, &mut seq, step);
    r1.accumulate_assign(&obs1, &mut seq, step);
    r2.accumulate_assign(&obs2, &mut seq, step);
    combined.accumulate_assign(&obs_all, &mut comb, step);
    assert_eq!(seq, [11122, 2, 31214, 41332, 51524, 62123, 7, 83133]);
    assert_eq!(seq, comb);

    // Transmitting a shortened coordinate across a round fails binding.
    let bad_round = Schedule::from_indices(8, &[7, 6, 1]).unwrap();
    assert_eq!(
        sh.bind(&bad_round),
        Err(RateMatchError::ShortenedTransmitted { index: 1 })
    );
}

#[test]
fn shortening_word_boundaries_canonical_equality_and_adjacency() {
    let sh0 = Shortening::new(0, &[]).unwrap();
    assert_eq!(sh0.code_len(), 0);
    assert_eq!(sh0.count(), 0);
    assert!(sh0.is_empty());
    assert!(sh0.indices().is_empty());
    let sel0 = sh0.selection().unwrap();
    assert_wire_schedule(&sel0, &[], &[]);
    let bound0 = sh0.bind(&sel0).unwrap();
    assert_eq!(bound0.punctured_count(), 0);
    assert_eq!(bound0.shortened_count(), 0);

    for n in [1usize, 63, 64, 65, 127, 128, 129] {
        // Empty shortening S.
        let empty = Shortening::new(n, &[]).unwrap();
        assert!(empty.is_empty());
        assert_eq!(empty.count(), 0);
        let sel_empty = empty.selection().unwrap();
        assert_eq!(sel_empty, Schedule::identity(n).unwrap());
        let bound_empty = empty.bind(&sel_empty).unwrap();
        assert_eq!(bound_empty.punctured_count(), 0);
        assert_eq!(bound_empty.shortened_count(), 0);

        // Full shortening S (reversed order matches ascending canonical form).
        let asc: Vec<u32> = (0..u32::try_from(n).unwrap()).collect();
        let rev: Vec<u32> = asc.iter().copied().rev().collect();
        let full_asc = Shortening::new(n, &asc).unwrap();
        let full_rev = Shortening::new(n, &rev).unwrap();
        assert_eq!(full_asc, full_rev);
        assert_eq!(full_asc.indices(), asc.as_slice());
        assert_eq!(full_asc.count(), n);
        let sel_full = full_asc.selection().unwrap();
        assert_eq!(sel_full.code_len(), n);
        assert_eq!(sel_full.tx_len(), 0);
        for i in 0..n {
            assert!(sel_full.fibre(i).is_empty());
            assert!(full_asc.contains(i));
        }
        let bound_full = full_asc.bind(&sel_full).unwrap();
        assert_eq!(bound_full.punctured_count(), 0);
        assert_eq!(bound_full.shortened_count(), n);

        // Endpoint shortening {0, N-1} (or {0} when N=1).
        let last = u32::try_from(n - 1).unwrap();
        let endpoints_asc_buf = [0u32, last];
        let endpoints_rev_buf = [last, 0u32];
        let (endpoints_asc, endpoints_rev) = if n == 1 {
            (&endpoints_asc_buf[..1], &endpoints_rev_buf[..1])
        } else {
            (&endpoints_asc_buf[..], &endpoints_rev_buf[..])
        };
        let sh_end_a = Shortening::new(n, endpoints_asc).unwrap();
        let sh_end_b = Shortening::new(n, endpoints_rev).unwrap();
        assert_eq!(sh_end_a, sh_end_b);
        assert_eq!(sh_end_a.indices(), endpoints_asc);
        assert!(sh_end_a.contains(0));
        assert!(sh_end_a.contains(n - 1));
        if n > 2 {
            assert!(!sh_end_a.contains(1));
            assert!(!sh_end_a.contains(n - 2));
        }
        let sel_end = sh_end_a.selection().unwrap();
        let expected_tx_end: Vec<u32> = if n <= 2 {
            Vec::new()
        } else {
            (1..u32::try_from(n - 1).unwrap()).collect()
        };
        assert_eq!(sel_end.tx_to_code(), expected_tx_end.as_slice());
        assert!(sel_end.fibre(0).is_empty());
        assert!(sel_end.fibre(n - 1).is_empty());
        for i in 1..n.saturating_sub(1) {
            assert_eq!(sel_end.fibre(i), &[u32::try_from(i - 1).unwrap()]);
        }
        let bound_end = sh_end_a.bind(&sel_end).unwrap();
        assert_eq!(bound_end.punctured_count(), 0);
        assert_eq!(bound_end.shortened_count(), endpoints_asc.len());
    }

    // Word-boundary {63, 64} across 65, 127, 128, 129.
    for n in [65usize, 127, 128, 129] {
        let b_a = Shortening::new(n, &[64, 63]).unwrap();
        let b_b = Shortening::new(n, &[63, 64]).unwrap();
        assert_eq!(b_a, b_b);
        assert_eq!(b_a.indices(), &[63, 64]);
        assert!(!b_a.contains(62));
        assert!(b_a.contains(63));
        assert!(b_a.contains(64));
        if n > 65 {
            assert!(!b_a.contains(65));
        }
        let sel = b_a.selection().unwrap();
        let expected_tx: Vec<u32> = (0..u32::try_from(n).unwrap())
            .filter(|&i| i != 63 && i != 64)
            .collect();
        assert_eq!(sel.tx_to_code(), expected_tx.as_slice());
        assert!(sel.fibre(63).is_empty());
        assert!(sel.fibre(64).is_empty());
        assert_eq!(sel.fibre(62), &[62]);
        if n > 65 {
            assert_eq!(sel.fibre(65), &[63]);
        }
        let bound = b_a.bind(&sel).unwrap();
        assert_eq!(bound.punctured_count(), 0);
        assert_eq!(bound.shortened_count(), 2);
    }

    // Shortened coordinates immediately adjacent to repeated coordinates.
    let adj_sched = Schedule::from_indices(6, &[3, 3, 1, 3]).unwrap();
    let adj_sh = Shortening::new(6, &[4, 2]).unwrap();
    let adj_bound = adj_sh.bind(&adj_sched).unwrap();
    assert_wire_schedule(
        &adj_sched,
        &[3, 3, 1, 3],
        &[&[], &[2], &[], &[0, 1, 3], &[], &[]],
    );
    assert_eq!(adj_bound.shortened_count(), 2);
    assert_eq!(adj_bound.punctured_count(), 2);
    assert_eq!(adj_bound.classify(0), Coordinate::Punctured);
    assert_eq!(adj_bound.classify(1), Coordinate::Transmitted);
    assert_eq!(adj_bound.classify(2), Coordinate::Shortened);
    assert_eq!(adj_bound.classify(3), Coordinate::Transmitted);
    assert_eq!(adj_bound.classify(4), Coordinate::Shortened);
    assert_eq!(adj_bound.classify(5), Coordinate::Punctured);

    // Same adjacency across the 64-bit word boundary.
    let wb_sched = Schedule::from_indices(66, &[63, 63, 65, 63]).unwrap();
    let wb_sh = Shortening::new(66, &[64, 62]).unwrap();
    let wb_bound = wb_sh.bind(&wb_sched).unwrap();
    assert!(wb_sched.fibre(62).is_empty());
    assert_eq!(wb_sched.fibre(63), &[0, 1, 3]);
    assert!(wb_sched.fibre(64).is_empty());
    assert_eq!(wb_sched.fibre(65), &[2]);
    assert_eq!(wb_bound.shortened_count(), 2);
    assert_eq!(wb_bound.punctured_count(), 62);
    assert_eq!(wb_bound.classify(62), Coordinate::Shortened);
    assert_eq!(wb_bound.classify(63), Coordinate::Transmitted);
    assert_eq!(wb_bound.classify(64), Coordinate::Shortened);
    assert_eq!(wb_bound.classify(65), Coordinate::Transmitted);
}

#[test]
fn nonconstant_scatter_rows_fill_and_stateful_callback_traces() {
    // Nonconstant fill row [10, 20, 30] on an injective non-bijective schedule.
    let inj = Schedule::keep(5, &[3, 1]).unwrap();
    assert_wire_schedule(&inj, &[3, 1], &[&[], &[1], &[], &[0], &[]]);
    let tx_rows = [101i32, 102, 103, 201, 202, 203];
    let mut scattered = [0i32; 15];
    inj.scatter_rows_into(&tx_rows, 3, &[10, 20, 30], &mut scattered);
    assert_eq!(
        scattered,
        [
            10, 20, 30, 201, 202, 203, 10, 20, 30, 101, 102, 103, 10, 20, 30
        ]
    );
    let mut gathered = [0i32; 6];
    inj.gather_rows_into(&scattered, 3, &mut gathered);
    assert_eq!(gathered, tx_rows);

    // Stateful callback trace for fold_into.
    let sched = Schedule::from_indices(4, &[2, 0, 2, 3, 2]).unwrap();
    assert_wire_schedule(&sched, &[2, 0, 2, 3, 2], &[&[1], &[], &[0, 2, 4], &[3]]);

    let fold_src = [1i32, 2, 3, 4, 5];
    let mut folded = [(0usize, 0i32); 4];
    let fold_trace: RefCell<Vec<(&'static str, usize, i32)>> = RefCell::new(Vec::new());
    sched.fold_into(
        &fold_src,
        &mut folded,
        |i| {
            fold_trace.borrow_mut().push(("init", i, 0));
            (i, (i32::try_from(i).unwrap() + 1) * 10)
        },
        |slot, &v| {
            fold_trace.borrow_mut().push(("update", slot.0, v));
            slot.1 = slot.1 * 10 + v;
        },
    );
    assert_eq!(
        fold_trace.into_inner(),
        [
            ("init", 0, 0),
            ("init", 1, 0),
            ("init", 2, 0),
            ("init", 3, 0),
            ("update", 2, 1),
            ("update", 0, 2),
            ("update", 2, 3),
            ("update", 3, 4),
            ("update", 2, 5),
        ]
    );
    assert_eq!(folded, [(0, 102), (1, 20), (2, 30135), (3, 404)]);

    // Stateful callback trace for accumulate_assign.
    let mut acc = [(0usize, 1i32), (1, 2), (2, 3), (3, 4)];
    let mut acc_trace: Vec<(usize, i32)> = Vec::new();
    sched.accumulate_assign(&[7, 8, 9, 6, 5], &mut acc, |slot, &v| {
        acc_trace.push((slot.0, v));
        slot.1 = slot.1 * 10 + v;
    });
    assert_eq!(acc_trace, [(2, 7), (0, 8), (2, 9), (3, 6), (2, 5)]);
    assert_eq!(acc, [(0, 18), (1, 2), (2, 3795), (3, 46)]);

    // Stateful callback trace for accumulate_rows_assign.
    let row_rx = [7i32, 70, 8, 80, 9, 90, 6, 60, 5, 50];
    let mut row_acc = [1i32, 10, 2, 20, 3, 30, 4, 40];
    let mut row_trace: Vec<(i32, i32, i32, i32)> = Vec::new();
    sched.accumulate_rows_assign(&row_rx, 2, &mut row_acc, |dst, src| {
        row_trace.push((dst[0], dst[1], src[0], src[1]));
        dst[0] = dst[0] * 10 + src[0];
        dst[1] = dst[1] * 100 + src[1];
    });
    assert_eq!(
        row_trace,
        [
            (3, 30, 7, 70),
            (1, 10, 8, 80),
            (37, 3070, 9, 90),
            (4, 40, 6, 60),
            (379, 307090, 5, 50),
        ]
    );
    assert_eq!(row_acc, [18, 1080, 2, 20, 3795, 30709050, 46, 4060]);
}
