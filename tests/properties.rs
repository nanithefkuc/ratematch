use core::cell::RefCell;
use ratematch::RateMatchError;
use ratematch::interleave::{
    Padding, bit_reversal, permuted_columns, qpp, rectangular, subblocks, triangular,
};
use ratematch::schedule::{Schedule, Shortening};

struct SplitMix64(u64);

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        assert!(upper > 0);
        (self.next_u64() % (upper as u64)) as usize
    }

    fn next_i64(&mut self, abs_bound: i64) -> i64 {
        let span = (abs_bound as u64) * 2 + 1;
        (self.next_u64() % span) as i64 - abs_bound
    }

    fn random_schedule(&mut self, code_len: usize, tx_len: usize) -> Schedule {
        if tx_len == 0 {
            return Schedule::from_indices(code_len, &[]).unwrap();
        }
        assert!(code_len > 0);
        let tx: Vec<u32> = (0..tx_len)
            .map(|_| u32::try_from(self.next_usize(code_len)).unwrap())
            .collect();
        Schedule::from_indices(code_len, &tx).unwrap()
    }

    fn random_perm_vec(&mut self, n: usize) -> Vec<u32> {
        let mut perm: Vec<u32> = (0..u32::try_from(n).unwrap()).collect();
        for i in (1..n).rev() {
            let j = self.next_usize(i + 1);
            perm.swap(i, j);
        }
        perm
    }

    fn random_permutation(&mut self, n: usize) -> Schedule {
        let perm = self.random_perm_vec(n);
        Schedule::permutation(&perm).unwrap()
    }
}

fn for_each_small_map(n: usize, m: usize, mut f: impl FnMut(&Schedule)) {
    if n == 0 {
        if m == 0 {
            let sched = Schedule::identity(0).unwrap();
            f(&sched);
        }
        return;
    }
    let mut digits = vec![0u32; m];
    let n_u32 = u32::try_from(n).unwrap();
    loop {
        let sched = Schedule::from_indices(n, &digits).unwrap();
        f(&sched);
        let mut pos = m;
        let mut carry = true;
        while pos > 0 && carry {
            pos -= 1;
            digits[pos] += 1;
            if digits[pos] == n_u32 {
                digits[pos] = 0;
            } else {
                carry = false;
            }
        }
        if carry {
            break;
        }
    }
}

fn for_each_permutation(n: usize, mut f: impl FnMut(&[u32])) {
    fn recurse(cur: &mut [u32], idx: usize, f: &mut impl FnMut(&[u32])) {
        if idx == cur.len() {
            f(cur);
            return;
        }
        for swap_idx in idx..cur.len() {
            cur.swap(idx, swap_idx);
            recurse(cur, idx + 1, f);
            cur.swap(idx, swap_idx);
        }
    }
    let mut buf: Vec<u32> = (0..u32::try_from(n).unwrap()).collect();
    recurse(&mut buf, 0, &mut f);
}

fn verify_partition_and_queries(sched: &Schedule) {
    let n = sched.code_len();
    let m = sched.tx_len();
    let pi = sched.tx_to_code();
    assert_eq!(pi.len(), m);

    let mut seen = vec![false; m];
    let mut total_multiplicity = 0usize;
    let mut nonzero_count = 0usize;
    let mut max_mult = 0usize;

    for i in 0..n {
        let f = sched.fibre(i);
        let mult = sched.multiplicity(i);
        assert_eq!(mult, f.len());
        assert!(f.windows(2).all(|w| w[0] < w[1]));

        for &j_u32 in f {
            let j = j_u32 as usize;
            assert!(j < m);
            assert_eq!(pi[j] as usize, i);
            assert!(!seen[j], "duplicate position {j} across fibres");
            seen[j] = true;
        }

        total_multiplicity += mult;
        nonzero_count += usize::from(mult > 0);
        max_mult = max_mult.max(mult);
    }

    assert_eq!(total_multiplicity, m);
    assert!(seen.iter().all(|&flag| flag));

    for (j, &code_u32) in pi.iter().enumerate() {
        let code = code_u32 as usize;
        assert!(code < n);
        let j_u32 = u32::try_from(j).unwrap();
        assert!(sched.fibre(code).binary_search(&j_u32).is_ok());
    }

    assert_eq!(sched.transmitted_count(), nonzero_count);
    assert_eq!(sched.omitted_count(), n - nonzero_count);
    assert_eq!(sched.max_multiplicity(), max_mult);
    assert_eq!(sched.is_injective(), max_mult <= 1);
    assert_eq!(sched.is_surjective(), nonzero_count == n);
    assert_eq!(sched.is_bijective(), max_mult <= 1 && nonzero_count == n);
}

fn verify_adjoint_multiplicity_and_scatter(sched: &Schedule, rng: &mut SplitMix64) {
    const STRIDE: usize = 3;
    let n = sched.code_len();
    let m = sched.tx_len();

    let x: Vec<i64> = (0..n).map(|_| rng.next_i64(500)).collect();
    let y: Vec<i64> = (0..m).map(|_| rng.next_i64(500)).collect();

    let mut gx = vec![0i64; m];
    sched.gather_into(&x, &mut gx);

    let mut gty_fold = vec![0i64; n];
    sched.fold_into(&y, &mut gty_fold, |_| 0i64, |acc, &v| *acc += v);

    let mut gty_acc = vec![0i64; n];
    sched.accumulate_assign(&y, &mut gty_acc, |acc, &v| *acc += v);
    assert_eq!(gty_fold, gty_acc);

    let lhs: i64 = gx.iter().zip(&y).map(|(&a, &b)| a * b).sum();
    let rhs: i64 = x.iter().zip(&gty_fold).map(|(&a, &b)| a * b).sum();
    assert_eq!(lhs, rhs);

    let mut gt_gx = vec![0i64; n];
    sched.fold_into(&gx, &mut gt_gx, |_| 0i64, |acc, &v| *acc += v);
    for (i, (&got, &xi)) in gt_gx.iter().zip(&x).enumerate() {
        let d_i = i64::try_from(sched.multiplicity(i)).unwrap();
        assert_eq!(got, d_i * xi);
    }

    // Fixed-stride row adjoint and multiplicity identity (stride = 3).
    let x_rows: Vec<i64> = (0..n * STRIDE).map(|_| rng.next_i64(500)).collect();
    let y_rows: Vec<i64> = (0..m * STRIDE).map(|_| rng.next_i64(500)).collect();

    let mut gx_rows = vec![0i64; m * STRIDE];
    sched.gather_rows_into(&x_rows, STRIDE, &mut gx_rows);

    let mut gty_rows = vec![0i64; n * STRIDE];
    sched.accumulate_rows_assign(&y_rows, STRIDE, &mut gty_rows, |dst, src| {
        for (d, s) in dst.iter_mut().zip(src) {
            *d += *s;
        }
    });

    let lhs_rows: i64 = gx_rows.iter().zip(&y_rows).map(|(&a, &b)| a * b).sum();
    let rhs_rows: i64 = x_rows.iter().zip(&gty_rows).map(|(&a, &b)| a * b).sum();
    assert_eq!(lhs_rows, rhs_rows);

    let mut gt_gx_rows = vec![0i64; n * STRIDE];
    sched.accumulate_rows_assign(&gx_rows, STRIDE, &mut gt_gx_rows, |dst, src| {
        for (d, s) in dst.iter_mut().zip(src) {
            *d += *s;
        }
    });
    for i in 0..n {
        let d_i = i64::try_from(sched.multiplicity(i)).unwrap();
        for k in 0..STRIDE {
            let expected = d_i * x_rows[i * STRIDE + k];
            assert_eq!(gt_gx_rows[i * STRIDE + k], expected);
        }
    }

    if sched.is_injective() {
        let fill = -777_777i64;
        let mut scattered = vec![0i64; n];
        sched.scatter_into(&gx, fill, &mut scattered);
        for (i, (&got, &xi)) in scattered.iter().zip(&x).enumerate() {
            let expected = if sched.multiplicity(i) == 1 { xi } else { fill };
            assert_eq!(got, expected);
        }

        let fill_row = [-11i64, -22, -33];
        let mut scattered_rows = vec![0i64; n * STRIDE];
        sched.scatter_rows_into(&gx_rows, STRIDE, &fill_row, &mut scattered_rows);
        for i in 0..n {
            let expected = if sched.multiplicity(i) == 1 {
                &x_rows[i * STRIDE..(i + 1) * STRIDE]
            } else {
                &fill_row[..]
            };
            assert_eq!(&scattered_rows[i * STRIDE..(i + 1) * STRIDE], expected);
        }
    }

    if sched.is_bijective() {
        let inv = sched.inverse().unwrap();
        let id = Schedule::identity(n).unwrap();
        assert_eq!(sched.then(&inv).unwrap(), id);
        assert_eq!(inv.then(sched).unwrap(), id);
        assert_eq!(inv.inverse().unwrap(), *sched);

        let mut inv_gathered = vec![0i64; n];
        inv.gather_into(&y, &mut inv_gathered);
        let mut scattered = vec![0i64; n];
        sched.scatter_into(&y, 0, &mut scattered);
        assert_eq!(inv_gathered, scattered);
    } else {
        assert_eq!(sched.inverse(), Err(RateMatchError::NotBijective));
    }
}

fn verify_non_associative_callback_order(sched: &Schedule, rng: &mut SplitMix64) {
    const STRIDE: usize = 3;
    let n = sched.code_len();
    let m = sched.tx_len();
    let pi = sched.tx_to_code();

    let rx_vals: Vec<(usize, i64)> = (0..m).map(|j| (j, rng.next_i64(500))).collect();
    let seeds: Vec<i64> = (0..n).map(|_| rng.next_i64(500)).collect();

    // 1. fold_into: verify init(0..N) before update(0..M) in exact global j order.
    let trace: RefCell<Vec<(u8, usize, usize)>> = RefCell::new(Vec::new());
    let mut folded = vec![(0usize, 0i64); n];
    sched.fold_into(
        &rx_vals,
        &mut folded,
        |i| {
            trace.borrow_mut().push((0, i, i));
            (i, seeds[i])
        },
        |slot, &(j, val)| {
            trace.borrow_mut().push((1, slot.0, j));
            slot.1 = slot.1.wrapping_mul(131).wrapping_add(val) ^ (j as i64);
        },
    );

    let events = trace.into_inner();
    assert_eq!(events.len(), n + m);
    for (i, &event) in events[..n].iter().enumerate() {
        assert_eq!(event, (0, i, i));
    }
    for (j, (&event, &code)) in events[n..].iter().zip(pi).enumerate() {
        assert_eq!(event, (1, code as usize, j));
    }

    let mut expected_fold: Vec<(usize, i64)> = seeds.iter().copied().enumerate().collect();
    for (j, (&code, &(_, val))) in pi.iter().zip(&rx_vals).enumerate() {
        let slot = &mut expected_fold[code as usize];
        slot.1 = slot.1.wrapping_mul(131).wrapping_add(val) ^ (j as i64);
    }
    assert_eq!(folded, expected_fold);

    // 2. accumulate_assign: verify exact j = 0..M order and untouched omitted slots.
    let mut acc: Vec<(usize, i64)> = seeds.iter().copied().enumerate().collect();
    let mut acc_trace: Vec<(usize, usize)> = Vec::new();
    sched.accumulate_assign(&rx_vals, &mut acc, |slot, &(j, val)| {
        acc_trace.push((slot.0, j));
        slot.1 = slot.1.wrapping_mul(131).wrapping_add(val) ^ (j as i64);
    });
    let expected_acc_trace: Vec<(usize, usize)> = pi
        .iter()
        .enumerate()
        .map(|(j, &c)| (c as usize, j))
        .collect();
    assert_eq!(acc_trace, expected_acc_trace);
    assert_eq!(acc, expected_fold);
    for (i, &(_, val)) in acc.iter().enumerate() {
        if sched.multiplicity(i) == 0 {
            assert_eq!(val, seeds[i]);
        }
    }

    // 3. accumulate_rows_assign: verify exact j = 0..M row update order.
    let row_rx: Vec<(usize, i64)> = (0..m * STRIDE)
        .map(|idx| (idx / STRIDE, rng.next_i64(500)))
        .collect();
    let row_seeds: Vec<(usize, i64)> = (0..n * STRIDE)
        .map(|idx| (idx / STRIDE, rng.next_i64(500)))
        .collect();
    let mut row_acc = row_seeds.clone();
    let mut row_trace: Vec<(usize, usize)> = Vec::new();

    sched.accumulate_rows_assign(&row_rx, STRIDE, &mut row_acc, |dst, src| {
        row_trace.push((dst[0].0, src[0].0));
        for (d, s) in dst.iter_mut().zip(src) {
            d.1 = d.1.wrapping_mul(131).wrapping_add(s.1) ^ (s.0 as i64);
        }
    });

    assert_eq!(row_trace, expected_acc_trace);
    let mut expected_rows = row_seeds.clone();
    for (j, &code) in pi.iter().enumerate() {
        let dst = &mut expected_rows[code as usize * STRIDE..(code as usize + 1) * STRIDE];
        let src = &row_rx[j * STRIDE..(j + 1) * STRIDE];
        for (d, s) in dst.iter_mut().zip(src) {
            d.1 = d.1.wrapping_mul(131).wrapping_add(s.1) ^ (s.0 as i64);
        }
    }
    assert_eq!(row_acc, expected_rows);
    for i in 0..n {
        if sched.multiplicity(i) == 0 {
            assert_eq!(
                &row_acc[i * STRIDE..(i + 1) * STRIDE],
                &row_seeds[i * STRIDE..(i + 1) * STRIDE]
            );
        }
    }
}

fn verify_composition_pair(a: &Schedule, b: &Schedule, rng: &mut SplitMix64) {
    const STRIDE: usize = 3;
    let c = a.then(b).unwrap();
    assert_eq!(c.code_len(), a.code_len());
    assert_eq!(c.tx_len(), b.tx_len());

    // Exact composed omission law: O_c = {i : F_i^a subseteq O_b}.
    for i in 0..a.code_len() {
        let omitted_in_c = c.multiplicity(i) == 0;
        let all_copies_omitted_in_b = a
            .fibre(i)
            .iter()
            .all(|&inter| b.multiplicity(inter as usize) == 0);
        assert_eq!(omitted_in_c, all_copies_omitted_in_b);
    }

    // Gather composition law: G_{a.then(b)} x == G_b (G_a x).
    let x: Vec<i64> = (0..a.code_len()).map(|_| rng.next_i64(1000)).collect();
    let mut ga_x = vec![0i64; a.tx_len()];
    let mut gb_ga_x = vec![0i64; b.tx_len()];
    let mut gc_x = vec![0i64; c.tx_len()];
    a.gather_into(&x, &mut ga_x);
    b.gather_into(&ga_x, &mut gb_ga_x);
    c.gather_into(&x, &mut gc_x);
    assert_eq!(gc_x, gb_ga_x);

    // Fixed-stride row gather composition law.
    let x_rows: Vec<i64> = (0..a.code_len() * STRIDE)
        .map(|_| rng.next_i64(1000))
        .collect();
    let mut ga_rows = vec![0i64; a.tx_len() * STRIDE];
    let mut gb_ga_rows = vec![0i64; b.tx_len() * STRIDE];
    let mut gc_rows = vec![0i64; c.tx_len() * STRIDE];
    a.gather_rows_into(&x_rows, STRIDE, &mut ga_rows);
    b.gather_rows_into(&ga_rows, STRIDE, &mut gb_ga_rows);
    c.gather_rows_into(&x_rows, STRIDE, &mut gc_rows);
    assert_eq!(gc_rows, gb_ga_rows);
}

fn verify_bijection_roundtrip(sched: &Schedule, rng: &mut SplitMix64) {
    const STRIDE: usize = 3;
    let n = sched.code_len();
    assert_eq!(sched.tx_len(), n);
    assert!(sched.is_bijective());

    let inv = sched.inverse().unwrap();
    let id = Schedule::identity(n).unwrap();
    assert_eq!(sched.then(&inv).unwrap(), id);
    assert_eq!(inv.then(sched).unwrap(), id);
    assert_eq!(inv.inverse().unwrap(), *sched);

    let x: Vec<i64> = (0..n).map(|_| rng.next_i64(10_000)).collect();
    let mut gathered = vec![0i64; n];
    let mut scattered = vec![0i64; n];
    sched.gather_into(&x, &mut gathered);
    sched.scatter_into(&gathered, -999_999, &mut scattered);
    assert_eq!(scattered, x);

    let x_rows: Vec<i64> = (0..n * STRIDE).map(|_| rng.next_i64(10_000)).collect();
    let mut gathered_rows = vec![0i64; n * STRIDE];
    let mut scattered_rows = vec![0i64; n * STRIDE];
    sched.gather_rows_into(&x_rows, STRIDE, &mut gathered_rows);
    sched.scatter_rows_into(&gathered_rows, STRIDE, &[-1, -2, -3], &mut scattered_rows);
    assert_eq!(scattered_rows, x_rows);
}

#[test]
fn exhaustive_small_maps_partition_adjoint_multiplicity_inverse_and_traces() {
    let mut rng = SplitMix64::new(0x1111_2222_3333_4444);
    for n in 0usize..=4 {
        for m in 0usize..=4 {
            let count = if n == 0 {
                usize::from(m == 0)
            } else {
                n.pow(u32::try_from(m).unwrap())
            };
            if count <= 256 {
                for_each_small_map(n, m, |sched| {
                    verify_partition_and_queries(sched);
                    verify_adjoint_multiplicity_and_scatter(sched, &mut rng);
                    verify_non_associative_callback_order(sched, &mut rng);
                });
            }
        }
    }
}

#[test]
fn prng_larger_maps_partition_adjoint_multiplicity_inverse_and_traces() {
    let mut rng = SplitMix64::new(0x5555_6666_7777_8888);

    let boundary_cases = [
        rng.random_schedule(0, 0),
        rng.random_schedule(1, 400),
        rng.random_schedule(250, 0),
        rng.random_schedule(250, 400),
        rng.random_permutation(250),
        Schedule::keep(250, &rng.random_perm_vec(250)[..120]).unwrap(),
    ];
    for sched in &boundary_cases {
        verify_partition_and_queries(sched);
        verify_adjoint_multiplicity_and_scatter(sched, &mut rng);
        verify_non_associative_callback_order(sched, &mut rng);
    }

    for _ in 0..36 {
        let n = 1 + rng.next_usize(250);
        let m = rng.next_usize(401);
        let sched = rng.random_schedule(n, m);
        verify_partition_and_queries(&sched);
        verify_adjoint_multiplicity_and_scatter(&sched, &mut rng);
        verify_non_associative_callback_order(&sched, &mut rng);
    }
}

#[test]
fn composition_gather_associativity_and_exact_omission_laws() {
    let mut rng = SplitMix64::new(0x9999_aaaa_bbbb_cccc);

    // Exhaustive composable pairs for dimensions in 0..=3.
    for m_a in 0..=3 {
        let mut a_list = Vec::new();
        for n_a in 0..=3 {
            for_each_small_map(n_a, m_a, |s| {
                a_list.push(Schedule::from_indices(s.code_len(), s.tx_to_code()).unwrap());
            });
        }
        let mut b_list = Vec::new();
        for m_b in 0..=3 {
            for_each_small_map(m_a, m_b, |s| {
                b_list.push(Schedule::from_indices(s.code_len(), s.tx_to_code()).unwrap());
            });
        }
        for a in &a_list {
            for b in &b_list {
                verify_composition_pair(a, b, &mut rng);
            }
        }
    }

    // Exhaustive associativity over dimensions in 0..=2.
    for m_a in 0..=2 {
        for m_b in 0..=2 {
            let mut a_list = Vec::new();
            for n_a in 0..=2 {
                for_each_small_map(n_a, m_a, |s| {
                    a_list.push(Schedule::from_indices(s.code_len(), s.tx_to_code()).unwrap());
                });
            }
            let mut b_list = Vec::new();
            for_each_small_map(m_a, m_b, |s| {
                b_list.push(Schedule::from_indices(s.code_len(), s.tx_to_code()).unwrap());
            });
            let mut c_list = Vec::new();
            for m_c in 0..=2 {
                for_each_small_map(m_b, m_c, |s| {
                    c_list.push(Schedule::from_indices(s.code_len(), s.tx_to_code()).unwrap());
                });
            }
            for a in &a_list {
                for b in &b_list {
                    for c in &c_list {
                        let left = a.then(b).unwrap().then(c).unwrap();
                        let right = a.then(&b.then(c).unwrap()).unwrap();
                        assert_eq!(left, right);
                    }
                }
            }
        }
    }

    // Larger PRNG composable triples up to N = 250, M = 400.
    for _ in 0..30 {
        let n_a = 1 + rng.next_usize(250);
        let m_a = 1 + rng.next_usize(300);
        let m_b = 1 + rng.next_usize(350);
        let m_c = rng.next_usize(401);
        let a = rng.random_schedule(n_a, m_a);
        let b = rng.random_schedule(m_a, m_b);
        let c = rng.random_schedule(m_b, m_c);

        verify_composition_pair(&a, &b, &mut rng);
        verify_composition_pair(&b, &c, &mut rng);

        let left = a.then(&b).unwrap().then(&c).unwrap();
        let right = a.then(&b.then(&c).unwrap()).unwrap();
        assert_eq!(left, right);
    }

    let mismatch_a = Schedule::identity(3).unwrap();
    let mismatch_b = Schedule::identity(4).unwrap();
    assert_eq!(
        mismatch_a.then(&mismatch_b),
        Err(RateMatchError::LengthMismatch {
            expected: 3,
            got: 4,
        })
    );
}

#[test]
fn bijection_inverse_exhaustive_and_prng_roundtrips() {
    let mut rng = SplitMix64::new(0xdddd_eeee_ffff_0001);

    for n in 0..=4 {
        for_each_permutation(n, |perm| {
            let sched = Schedule::permutation(perm).unwrap();
            verify_bijection_roundtrip(&sched, &mut rng);
        });
    }

    for n in [5usize, 16, 63, 64, 65, 128, 250] {
        for _ in 0..4 {
            let sched = rng.random_permutation(n);
            verify_bijection_roundtrip(&sched, &mut rng);
        }
    }
}

#[test]
fn harq_sequential_accumulation_matches_concatenated_rounds() {
    const STRIDE: usize = 3;
    let mut rng = SplitMix64::new(0x2468_ace0_1357_9bdf);

    for &(n, num_rounds, max_round_len) in &[(1, 3, 4), (8, 4, 15), (65, 4, 90), (250, 4, 100)] {
        let perm = rng.random_perm_vec(n);
        let shortened_len = if n > 1 { rng.next_usize(n / 2 + 1) } else { 0 };
        let shortened = &perm[..shortened_len];
        let eligible = &perm[shortened_len..];
        let sh = Shortening::new(n, shortened).unwrap();

        let mut rounds = Vec::with_capacity(num_rounds);
        let mut round_obs = Vec::with_capacity(num_rounds);
        let mut round_rows = Vec::with_capacity(num_rounds);
        let mut combined_tx = Vec::new();
        let mut combined_obs = Vec::new();
        let mut combined_rows = Vec::new();

        for _ in 0..num_rounds {
            let len = if eligible.is_empty() {
                0
            } else {
                rng.next_usize(max_round_len + 1)
            };
            let tx: Vec<u32> = (0..len)
                .map(|_| eligible[rng.next_usize(eligible.len())])
                .collect();
            let sched = Schedule::from_indices(n, &tx).unwrap();
            assert!(sh.bind(&sched).is_ok());

            let obs: Vec<i64> = (0..len).map(|_| rng.next_i64(500)).collect();
            let rows: Vec<i64> = (0..len * STRIDE).map(|_| rng.next_i64(500)).collect();

            combined_tx.extend_from_slice(&tx);
            combined_obs.extend_from_slice(&obs);
            combined_rows.extend_from_slice(&rows);
            rounds.push(sched);
            round_obs.push(obs);
            round_rows.push(rows);
        }

        let combined = Schedule::from_indices(n, &combined_tx).unwrap();
        assert!(sh.bind(&combined).is_ok());

        let seeds: Vec<i64> = (0..n).map(|_| rng.next_i64(500)).collect();
        let mut seq_nonassoc = seeds.clone();
        let mut comb_nonassoc = seeds.clone();
        let mut seq_add = vec![0i64; n];
        let mut comb_add = vec![0i64; n];

        let nonassoc = |slot: &mut i64, &obs: &i64| {
            *slot = slot.wrapping_mul(131).wrapping_add(obs) ^ obs.rotate_left(3);
        };
        let additive = |slot: &mut i64, &obs: &i64| *slot += obs;

        for (sched, obs) in rounds.iter().zip(&round_obs) {
            sched.accumulate_assign(obs, &mut seq_nonassoc, nonassoc);
            sched.accumulate_assign(obs, &mut seq_add, additive);
        }
        combined.accumulate_assign(&combined_obs, &mut comb_nonassoc, nonassoc);
        combined.accumulate_assign(&combined_obs, &mut comb_add, additive);

        assert_eq!(seq_nonassoc, comb_nonassoc);
        assert_eq!(seq_add, comb_add);
        for &s in shortened {
            assert_eq!(seq_nonassoc[s as usize], seeds[s as usize]);
            assert_eq!(seq_add[s as usize], 0);
        }

        let row_seeds: Vec<i64> = (0..n * STRIDE).map(|_| rng.next_i64(500)).collect();
        let mut seq_rows = row_seeds.clone();
        let mut comb_rows = row_seeds.clone();
        let row_update = |dst: &mut [i64], src: &[i64]| {
            for (d, s) in dst.iter_mut().zip(src) {
                *d = d.wrapping_mul(131).wrapping_add(*s);
            }
        };
        for (sched, rows) in rounds.iter().zip(&round_rows) {
            sched.accumulate_rows_assign(rows, STRIDE, &mut seq_rows, row_update);
        }
        combined.accumulate_rows_assign(&combined_rows, STRIDE, &mut comb_rows, row_update);
        assert_eq!(seq_rows, comb_rows);
    }
}

#[test]
fn widened_vs_finite_bound_saturating_llr_accumulation() {
    const MAX: i32 = 63;
    let sched = Schedule::from_indices(1, &[0, 0, 0]).unwrap();
    let llrs = [60i32, 60, -60];

    let mut widened = [0i64; 1];
    sched.fold_into(
        &llrs,
        &mut widened,
        |_| 0i64,
        |acc, &v| *acc += i64::from(v),
    );
    assert_eq!(widened, [60]);
    assert_eq!(widened[0].clamp(-i64::from(MAX), i64::from(MAX)), 60);

    let mut sat = [0i32; 1];
    sched.fold_into(
        &llrs,
        &mut sat,
        |_| 0i32,
        |acc, &v| *acc = (*acc + v).clamp(-MAX, MAX),
    );
    assert_eq!(sat, [3]);

    // Reordering to [60, -60, 60] changes the saturating result to 60 while
    // widened accumulation stays 60, proving global j-order sensitivity.
    let reordered = [60i32, -60, 60];
    let mut sat_reordered = [0i32; 1];
    sched.accumulate_assign(&reordered, &mut sat_reordered, |acc, &v| {
        *acc = (*acc + v).clamp(-MAX, MAX);
    });
    assert_eq!(sat_reordered, [60]);

    // Embedded multi-coordinate schedule with stride-2 LLR rows.
    let multi = Schedule::from_indices(3, &[0, 2, 0, 0]).unwrap();
    let row_llrs = [60i32, 60, 15, -15, 60, -60, -60, 60];
    let mut sat_rows = [0i32; 6];
    let mut wide_rows = [0i64; 6];
    multi.accumulate_rows_assign(&row_llrs, 2, &mut sat_rows, |dst, src| {
        for (d, s) in dst.iter_mut().zip(src) {
            *d = (*d + *s).clamp(-MAX, MAX);
        }
    });
    multi.accumulate_rows_assign(&row_llrs, 2, &mut wide_rows, |dst, src| {
        for (d, s) in dst.iter_mut().zip(src) {
            *d += i64::from(*s);
        }
    });
    assert_eq!(sat_rows, [3, 60, 0, 0, 15, -15]);
    assert_eq!(wide_rows, [60, 60, 0, 0, 15, -15]);
}

fn spec_rectangular(len: usize, cols: usize, padding: Padding) -> Vec<u32> {
    if len == 0 {
        return Vec::new();
    }
    let q = len / cols;
    let s = len % cols;
    if padding == Padding::Leading && s != 0 && q == 0 {
        return (0..u32::try_from(len).unwrap()).collect();
    }
    let rows = len.div_ceil(cols);
    let d = if padding == Padding::Leading && s != 0 {
        cols - s
    } else {
        0
    };
    let active_cols = if padding == Padding::Trailing || s == 0 {
        cols.min(len)
    } else {
        cols
    };
    let mut out = Vec::with_capacity(len);
    for c in 0..active_cols {
        for r in 0..rows {
            let cell = r * cols + c;
            if cell >= d && cell - d < len {
                out.push(u32::try_from(cell - d).unwrap());
            }
        }
    }
    out
}

fn spec_permuted_columns(len: usize, column_order: &[u32], padding: Padding) -> Vec<u32> {
    if len == 0 {
        return Vec::new();
    }
    let cols = column_order.len();
    let rows = len.div_ceil(cols);
    let s = len % cols;
    let d = if padding == Padding::Leading && s != 0 {
        cols - s
    } else {
        0
    };
    let mut out = Vec::with_capacity(len);
    for &col in column_order {
        for r in 0..rows {
            let cell = r * cols + (col as usize);
            if cell >= d && cell - d < len {
                out.push(u32::try_from(cell - d).unwrap());
            }
        }
    }
    out
}

fn spec_triangular(len: usize) -> Vec<u32> {
    let mut t = 0usize;
    while t * (t + 1) / 2 < len {
        t += 1;
    }
    let mut grid = Vec::with_capacity(t);
    let mut next = 0usize;
    for r in 0..t {
        let row_len = t - r;
        let mut row = Vec::with_capacity(row_len);
        for _ in 0..row_len {
            if next < len {
                row.push(Some(u32::try_from(next).unwrap()));
                next += 1;
            } else {
                row.push(None);
            }
        }
        grid.push(row);
    }
    let mut out = Vec::with_capacity(len);
    for c in 0..t {
        for row in grid.iter().take(t - c) {
            if let Some(val) = row[c] {
                out.push(val);
            }
        }
    }
    out
}

fn spec_bit_reversal(len: usize) -> Vec<u32> {
    let bits = len.trailing_zeros();
    (0..len)
        .map(|j| {
            let mut rev = 0u32;
            for b in 0..bits {
                rev = (rev << 1) | (((u32::try_from(j).unwrap()) >> b) & 1);
            }
            rev
        })
        .collect()
}

fn spec_qpp(len: usize, f1: u32, f2: u32) -> Result<Vec<u32>, u32> {
    if len == 0 {
        return Ok(Vec::new());
    }
    let k = u128::try_from(len).unwrap();
    let f1_u128 = u128::from(f1);
    let f2_u128 = u128::from(f2);
    let mut seen = vec![false; len];
    let mut out = Vec::with_capacity(len);
    for j in 0..len {
        let j_u128 = u128::try_from(j).unwrap();
        let val = u32::try_from((f1_u128 * j_u128 + f2_u128 * j_u128 * j_u128) % k).unwrap();
        if seen[val as usize] {
            return Err(val);
        }
        seen[val as usize] = true;
        out.push(val);
    }
    Ok(out)
}

#[test]
fn interleave_parameter_sweeps_against_independent_specs() {
    let mut rng = SplitMix64::new(0xfeed_face_cafe_beef);

    // 1. Rectangular sweep.
    for len in 0..=35 {
        for cols in [1usize, 2, 3, 4, 5, 7, 8, 16, 40, 100] {
            for padding in [Padding::Leading, Padding::Trailing] {
                let sched = rectangular(len, cols, padding).unwrap();
                let expected = spec_rectangular(len, cols, padding);
                assert_eq!(sched.tx_to_code(), expected.as_slice());
                verify_bijection_roundtrip(&sched, &mut rng);
            }
        }
    }

    // 2. Permuted columns sweep.
    for cols in [1usize, 2, 3, 4, 5, 7] {
        let asc: Vec<u32> = (0..u32::try_from(cols).unwrap()).collect();
        let rev: Vec<u32> = asc.iter().copied().rev().collect();
        let rand1 = rng.random_perm_vec(cols);
        let rand2 = rng.random_perm_vec(cols);
        for order in [&asc, &rev, &rand1, &rand2] {
            for len in 0..=28 {
                for padding in [Padding::Leading, Padding::Trailing] {
                    let sched = permuted_columns(len, order, padding).unwrap();
                    assert_eq!(
                        sched.tx_to_code(),
                        spec_permuted_columns(len, order, padding).as_slice()
                    );
                    verify_bijection_roundtrip(&sched, &mut rng);
                }
            }
        }
    }

    // 3. Subblocks sweep.
    for blocks in 1..=7 {
        let rev: Vec<u32> = (0..u32::try_from(blocks).unwrap()).rev().collect();
        let rand_order = rng.random_perm_vec(blocks);
        for order in [&rev, &rand_order] {
            for block_size in 0..=8 {
                let len = blocks * block_size;
                let sched = subblocks(len, order).unwrap();
                let mut expected = Vec::with_capacity(len);
                for &b in order {
                    let start = (b as usize) * block_size;
                    for idx in start..start + block_size {
                        expected.push(u32::try_from(idx).unwrap());
                    }
                }
                assert_eq!(sched.tx_to_code(), expected.as_slice());
                verify_bijection_roundtrip(&sched, &mut rng);
            }
        }
    }

    // 4. Triangular sweep across triangle boundaries.
    for len in (0..=66).chain([100usize, 250]) {
        let sched = triangular(len).unwrap();
        let expected = spec_triangular(len);
        assert_eq!(sched.tx_to_code(), expected.as_slice());
        verify_bijection_roundtrip(&sched, &mut rng);
    }

    // 5. Bit-reversal sweep across powers of two.
    for m in 0..=9 {
        let len = 1usize << m;
        let sched = bit_reversal(len).unwrap();
        let expected = spec_bit_reversal(len);
        assert_eq!(sched.tx_to_code(), expected.as_slice());
        assert_eq!(sched.inverse().unwrap(), sched);
        verify_bijection_roundtrip(&sched, &mut rng);
    }

    // 6. QPP sweep across valid and invalid parameters, including huge coefficients.
    let qpp_cases: &[(usize, u32, u32)] = &[
        (0, 7, 11),
        (1, 7, 11),
        (2, 1, 0),
        (2, 0, 1),
        (3, 2, 0),
        (4, 1, 2),
        (4, 0, 0),
        (5, 3, 0),
        (6, 1, 3),
        (8, 1, 2),
        (8, 1, 1),
        (12, 5, 6),
        (16, 3, 4),
        (24, 5, 6),
        (40, 3, 10),
        (48, 7, 12),
        (64, 7, 16),
        (128, 19, 32),
        (256, 15, 32),
        (256, u32::MAX, u32::MAX - 1),
    ];
    for &(len, f1, f2) in qpp_cases {
        match spec_qpp(len, f1, f2) {
            Ok(expected) => {
                let sched = qpp(len, f1, f2).unwrap();
                assert_eq!(sched.tx_to_code(), expected.as_slice());
                verify_bijection_roundtrip(&sched, &mut rng);
            }
            Err(dup) => {
                assert_eq!(
                    qpp(len, f1, f2),
                    Err(RateMatchError::NotPermutation { index: dup })
                );
            }
        }
    }

    for len in [4usize, 8, 16, 32, 64, 128] {
        for _ in 0..12 {
            let f1 = u32::try_from(rng.next_usize(1000)).unwrap();
            let f2 = u32::try_from(rng.next_usize(1000)).unwrap();
            match spec_qpp(len, f1, f2) {
                Ok(expected) => {
                    let sched = qpp(len, f1, f2).unwrap();
                    assert_eq!(sched.tx_to_code(), expected.as_slice());
                    verify_bijection_roundtrip(&sched, &mut rng);
                }
                Err(dup) => {
                    assert_eq!(
                        qpp(len, f1, f2),
                        Err(RateMatchError::NotPermutation { index: dup })
                    );
                }
            }
        }
    }
}

#[test]
fn run_compressed_and_scattered_branches_match_reference_semantics() {
    let mut rng = SplitMix64::new(0xabcd_1234_5678_9abc);

    // 1. Ascending injective runs with leading, middle, and trailing omitted gaps.
    let mut ldpc_kept = Vec::with_capacity(192);
    for blk in 0..4u32 {
        let base = blk * 64;
        ldpc_kept.extend(base..base + 48);
    }
    let lead_mid_trail: Vec<u32> = (16..48).chain(64..96).collect();
    let mid_only: Vec<u32> = (0..40).chain(80..128).collect();
    let asc_schedules = [
        Schedule::keep(256, &ldpc_kept).unwrap(),
        Schedule::keep(128, &lead_mid_trail).unwrap(),
        Schedule::keep(128, &mid_only).unwrap(),
        Schedule::drop(128, &(0..24).chain(96..128).collect::<Vec<u32>>()).unwrap(),
    ];

    // 2. Non-ascending injective runs (wrapping circular and permuted kept blocks).
    let permuted_blocks: Vec<u32> = (128..192).chain(0..64).collect();
    let wrap_schedules = [
        Schedule::circular(128, 96, 96, &[0, 1, 2, 3]).unwrap(),
        Schedule::keep(256, &permuted_blocks).unwrap(),
    ];

    // 3. Bijective run-compressed schedules.
    let sub = subblocks(128, &[2, 0, 3, 1]).unwrap();
    let sub_inv = sub.inverse().unwrap();
    let bij_schedules = [Schedule::identity(128).unwrap(), sub, sub_inv];

    // 4. Non-injective repeated run-compressed schedules.
    let rep_schedules = [
        Schedule::repeat(64, 3).unwrap(),
        Schedule::circular(128, 24, 300, &[0, 1, 2, 3, 4, 5, 6, 7]).unwrap(),
    ];

    // 5. Scattered non-bijective injective schedules (runs empty) & zero-tx schedules.
    let scattered_inj = [
        Schedule::keep(128, &(0..128u32).step_by(4).collect::<Vec<u32>>()).unwrap(),
        Schedule::keep(64, &[]).unwrap(),
    ];

    for sched in asc_schedules
        .iter()
        .chain(&wrap_schedules)
        .chain(&bij_schedules)
        .chain(&rep_schedules)
        .chain(&scattered_inj)
    {
        verify_partition_and_queries(sched);
        verify_adjoint_multiplicity_and_scatter(sched, &mut rng);
        verify_non_associative_callback_order(sched, &mut rng);

        // Exercise stride=1 and stride=4 in row gather/scatter/accumulate too.
        for &stride in &[1usize, 4usize] {
            let n = sched.code_len();
            let m = sched.tx_len();
            let src_rows: Vec<i64> = (0..n * stride).map(|_| rng.next_i64(200)).collect();
            let mut gathered = vec![0i64; m * stride];
            sched.gather_rows_into(&src_rows, stride, &mut gathered);
            for (j, &c) in sched.tx_to_code().iter().enumerate() {
                assert_eq!(
                    &gathered[j * stride..(j + 1) * stride],
                    &src_rows[c as usize * stride..(c as usize + 1) * stride]
                );
            }

            if sched.is_injective() {
                let fill: Vec<i64> = (0..stride).map(|k| -100 - k as i64).collect();
                let mut scattered = vec![999i64; n * stride];
                sched.scatter_rows_into(&gathered, stride, &fill, &mut scattered);
                for i in 0..n {
                    let expected = if sched.multiplicity(i) == 1 {
                        &src_rows[i * stride..(i + 1) * stride]
                    } else {
                        fill.as_slice()
                    };
                    assert_eq!(&scattered[i * stride..(i + 1) * stride], expected);
                }
            }

            let row_rx: Vec<(usize, i64)> = (0..m * stride)
                .map(|idx| (idx / stride, rng.next_i64(200)))
                .collect();
            let mut acc_fast = vec![(0usize, 0i64); n * stride];
            for (idx, slot) in acc_fast.iter_mut().enumerate() {
                slot.0 = idx / stride;
                slot.1 = rng.next_i64(50);
            }
            let mut acc_ref = acc_fast.clone();
            sched.accumulate_rows_assign(&row_rx, stride, &mut acc_fast, |dst, src| {
                for (d, s) in dst.iter_mut().zip(src) {
                    d.1 = d.1.wrapping_mul(17).wrapping_add(s.1) ^ (s.0 as i64);
                }
            });
            for (j, &c) in sched.tx_to_code().iter().enumerate() {
                let dst = &mut acc_ref[c as usize * stride..(c as usize + 1) * stride];
                let src = &row_rx[j * stride..(j + 1) * stride];
                for (d, s) in dst.iter_mut().zip(src) {
                    d.1 = d.1.wrapping_mul(17).wrapping_add(s.1) ^ (s.0 as i64);
                }
            }
            assert_eq!(acc_fast, acc_ref);
        }
    }

    // Canonical Schedule::eq across distinct constructor paths (run-compressed vs equivalent).
    let indices_32: Vec<u32> = (0..32).collect();
    let id = Schedule::identity(32).unwrap();
    assert_eq!(id, rectangular(32, 1, Padding::Trailing).unwrap());
    assert_eq!(id, subblocks(32, &[0]).unwrap());
    assert_eq!(id, Schedule::permutation(&indices_32).unwrap());
    assert_eq!(id, Schedule::from_indices(32, &indices_32).unwrap());

    // Medium-run chunking path (> 2048 bytes and <= 8192 bytes, e.g. n = 4096 16-block LDPC keep).
    let ldpc_4096_kept: Vec<u32> = (0..4u32)
        .flat_map(|blk| {
            let base = blk * 1024;
            base..base + 768
        })
        .collect();
    let ldpc_4096 = Schedule::keep(4096, &ldpc_4096_kept).unwrap();
    let src_i32: Vec<i32> = (0..4096).map(|k| k * 3 - 500).collect();
    let mut tx_i32 = vec![0i32; 3072];
    ldpc_4096.gather_into(&src_i32, &mut tx_i32);
    for (j, &idx) in ldpc_4096_kept.iter().enumerate() {
        assert_eq!(tx_i32[j], src_i32[idx as usize]);
    }
    let src_f32: Vec<f32> = tx_i32.iter().map(|&v| v as f32).collect();
    let mut out_f32 = vec![99.0f32; 4096];
    ldpc_4096.scatter_into(&src_f32, -1.0f32, &mut out_f32);
    for i in 0..4096usize {
        let expected = if (i % 1024) < 768 {
            src_i32[i] as f32
        } else {
            -1.0f32
        };
        assert_eq!(out_f32[i].to_bits(), expected.to_bits());
    }

    // >16-run stack overflow fallback in run extraction (32 subblocks).
    let order_32 = rng.random_perm_vec(32);
    let sub_32 = subblocks(256, &order_32).unwrap();
    verify_partition_and_queries(&sub_32);
    verify_bijection_roundtrip(&sub_32, &mut rng);
}
