//! Steady-state allocation proofs, counted via a process-wide global allocator.
//!
//! All cases run sequentially inside one `#[test]` function so parallel threads
//! cannot contaminate the allocation counter.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use ratematch::RateMatchError;
use ratematch::interleave::{self, Padding};
use ratematch::schedule::{Coordinate, Schedule, Shortening};

thread_local! {
    // Per-thread tally: libtest runs each `#[test]` on its own worker thread,
    // so a process-global counter would also see the harness thread's
    // allocations and flake. A `const` initializer avoids lazy TLS init so
    // touching it inside the allocator hook never re-enters `alloc`.
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

fn alloc_count() -> usize {
    ALLOCS.with(Cell::get)
}

fn record_alloc() {
    let _ = ALLOCS.try_with(|n| n.set(n.get().wrapping_add(1)));
}

struct Counting;

// SAFETY:
// ALLOCATION CONTRACT
// SINCE: `alloc`, `alloc_zeroed`, `dealloc`, and `realloc` forward unchanged
//        layouts and pointers to `System`.
// THUS: returned storage and its release satisfy the `GlobalAlloc` contract.
// THREAD SAFETY & UNWINDING
// SINCE: `ALLOCS` is a const-initialized thread-local `Cell` updated via
//        `try_with` and wrapping arithmetic, and `System` is thread-safe.
// THUS: allocator callbacks neither race nor unwind.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_alloc();
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `layout` is the caller-validated `GlobalAlloc::alloc` layout.
        // THUS: forwarding `layout` to `System.alloc` satisfies its contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_alloc();
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `layout` is the caller-validated `GlobalAlloc::alloc_zeroed` layout.
        // THUS: forwarding `layout` to `System.alloc_zeroed` satisfies its contract.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `ptr` came from `System` with this identical `layout` per
        //        the `GlobalAlloc::dealloc` contract.
        // THUS: forwarding `(ptr, layout)` to `System.dealloc` is sound.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record_alloc();
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `ptr` and `layout` came from `System` per `GlobalAlloc::realloc`
        //        and `new_size` is forwarded unchanged.
        // THUS: forwarding `(ptr, layout, new_size)` to `System.realloc` is sound.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

#[test]
fn steady_state_paths_are_allocation_free() {
    let repeated = Schedule::from_indices(4, &[3, 0, 3, 2, 1, 3]).unwrap();
    let keep = Schedule::keep(6, &[4, 1, 5, 0]).unwrap();
    let qpp = interleave::qpp(8, 1, 2).unwrap();
    let perm_cols = interleave::permuted_columns(6, &[2, 0, 1], Padding::Leading).unwrap();
    let empty = Schedule::from_indices(0, &[]).unwrap();

    let harq_r1 = Schedule::circular(6, 0, 4, &[2]).unwrap();
    let harq_r2 = Schedule::circular(6, 4, 5, &[2]).unwrap();

    // Run-compressed schedules covering bijective, ascending injective,
    // non-ascending wrapping injective, and non-injective repeated branches.
    let run_bij = interleave::subblocks(64, &[2, 0, 3, 1]).unwrap();
    let ldpc_kept: Vec<u32> = (0..4u32)
        .flat_map(|blk| {
            let base = blk * 16;
            base..base + 12
        })
        .collect();
    let run_asc_inj = Schedule::keep(64, &ldpc_kept).unwrap();
    let run_wrap_inj = Schedule::circular(64, 48, 48, &[0, 1, 2, 3]).unwrap();
    let run_rep = Schedule::circular(64, 8, 160, &[0, 1, 2, 3]).unwrap();

    let sh_empty0 = Shortening::new(0, &[]).unwrap();
    let sh_empty4 = Shortening::new(4, &[]).unwrap();
    let sh_keep = Shortening::new(6, &[2]).unwrap();
    let sh_conflict = Shortening::new(6, &[3, 1]).unwrap();
    let sh_multi = Shortening::new(130, &[129, 64, 63, 2]).unwrap();
    let circ_multi_ok = Schedule::circular(130, 0, 120, &[129, 64, 63, 2]).unwrap();
    let circ_multi_bad = Schedule::circular(130, 0, 10, &[]).unwrap();

    gather_and_scatter_never_allocate(&repeated, &keep, &qpp, &perm_cols, &empty);
    fold_and_accumulate_never_allocate(&repeated, &keep, &qpp, &empty);
    run_compressed_transfers_never_allocate(&run_bij, &run_asc_inj, &run_wrap_inj, &run_rep);
    harq_multi_round_accumulation_never_allocates(&harq_r1, &harq_r2);
    queries_never_allocate(&repeated, &keep, &qpp, &empty);
    shortening_and_binding_never_allocate(
        &keep,
        &sh_empty0,
        &sh_empty4,
        &sh_keep,
        &sh_conflict,
        &sh_multi,
        &circ_multi_ok,
        &circ_multi_bad,
    );
    the_counter_observes_a_real_allocation();
}

fn gather_and_scatter_never_allocate(
    repeated: &Schedule,
    keep: &Schedule,
    qpp: &Schedule,
    perm_cols: &Schedule,
    empty: &Schedule,
) {
    let rep_src = [10i32, 20, 30, 40];
    let mut rep_tx = [0i32; 6];
    let rep_row_src = [1i32, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    let mut rep_row_tx = [0i32; 18];

    let keep_src = [10i32, 20, 30, 40, 50, 60];
    let mut keep_tx = [0i32; 4];
    let mut keep_recovered = [0i32; 6];
    let keep_row_src = [0i32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    let mut keep_row_tx = [0i32; 8];
    let mut keep_row_out = [0i32; 12];

    let qpp_src = [0i32, 1, 2, 3, 4, 5, 6, 7];
    let mut qpp_tx = [0i32; 8];
    let mut qpp_out = [0i32; 8];

    let perm_row_src = [0i32, 10, 1, 11, 2, 12, 3, 13, 4, 14, 5, 15];
    let mut perm_row_tx = [0i32; 12];
    let mut perm_row_out = [0i32; 12];

    let empty_slice = [0i32; 0];
    let mut empty_out = [0i32; 0];

    let before = alloc_count();
    repeated.gather_into(&rep_src, &mut rep_tx);
    repeated.gather_rows_into(&rep_row_src, 3, &mut rep_row_tx);

    keep.gather_into(&keep_src, &mut keep_tx);
    keep.scatter_into(&keep_tx, -1, &mut keep_recovered);
    keep.gather_rows_into(&keep_row_src, 2, &mut keep_row_tx);
    keep.scatter_rows_into(&keep_row_tx, 2, &[99, 99], &mut keep_row_out);

    qpp.gather_into(&qpp_src, &mut qpp_tx);
    qpp.scatter_into(&qpp_tx, -1, &mut qpp_out);

    perm_cols.gather_rows_into(&perm_row_src, 2, &mut perm_row_tx);
    perm_cols.scatter_rows_into(&perm_row_tx, 2, &[0, 0], &mut perm_row_out);

    empty.gather_into(&empty_slice, &mut empty_out);
    empty.gather_rows_into(&empty_slice, 2, &mut empty_out);
    empty.scatter_into(&empty_slice, -1, &mut empty_out);
    empty.scatter_rows_into(&empty_slice, 2, &[0, 0], &mut empty_out);

    black_box((
        &rep_tx,
        &rep_row_tx,
        &keep_recovered,
        &keep_row_out,
        &qpp_out,
        &perm_row_out,
    ));
    let counted = alloc_count() - before;

    assert_eq!(counted, 0, "gather/scatter allocated {counted} times");
    assert_eq!(rep_tx, [40, 10, 40, 30, 20, 40]);
    assert_eq!(keep_tx, [50, 20, 60, 10]);
    assert_eq!(keep_recovered, [10, 20, -1, -1, 50, 60]);
    assert_eq!(keep_row_tx, [8, 9, 2, 3, 10, 11, 0, 1]);
    assert_eq!(keep_row_out, [0, 1, 2, 3, 99, 99, 99, 99, 8, 9, 10, 11]);
    assert_eq!(qpp_tx, [0, 3, 2, 5, 4, 7, 6, 1]);
    assert_eq!(qpp_out, qpp_src);
    assert_eq!(perm_row_out, perm_row_src);
}

fn fold_and_accumulate_never_allocate(
    repeated: &Schedule,
    keep: &Schedule,
    qpp: &Schedule,
    empty: &Schedule,
) {
    let rep_rx = [1i32, 2, 3, 4, 5, 6];
    let mut rep_folded = [0i32; 4];
    let mut rep_acc = [10i32, 20, 30, 40];
    let rep_row_rx = [
        1i32, 10, 100, 2, 20, 200, 3, 30, 300, 4, 40, 400, 5, 50, 500, 6, 60, 600,
    ];
    let mut rep_row_acc = [0i32; 12];

    let keep_rx = [10i32, 20, 30, 40];
    let mut keep_folded = [0i32; 6];
    let mut keep_acc = [1i32; 6];
    let keep_row_rx = [1i32, 2, 3, 4, 5, 6, 7, 8];
    let mut keep_row_acc = [10i32; 12];

    let qpp_rx = [1i32, 2, 3, 4, 5, 6, 7, 8];
    let mut qpp_folded = [0i32; 8];
    let mut qpp_acc = [0i32; 8];

    let empty_rx = [0i32; 0];
    let mut empty_acc = [0i32; 0];

    let before = alloc_count();
    repeated.fold_into(
        &rep_rx,
        &mut rep_folded,
        |i| (i32::try_from(i).unwrap_or(0) + 1) * 100,
        |acc, &v| *acc = *acc * 10 + v,
    );
    repeated.accumulate_assign(&rep_rx, &mut rep_acc, |slot, &v| *slot += v);
    repeated.accumulate_rows_assign(&rep_row_rx, 3, &mut rep_row_acc, |dst, src| {
        dst[0] += src[0];
        dst[1] += src[1];
        dst[2] += src[2];
    });

    keep.fold_into(&keep_rx, &mut keep_folded, |_| -1, |acc, &v| *acc = v);
    keep.accumulate_assign(&keep_rx, &mut keep_acc, |slot, &v| *slot += v);
    keep.accumulate_rows_assign(&keep_row_rx, 2, &mut keep_row_acc, |dst, src| {
        dst[0] += src[0];
        dst[1] += src[1];
    });

    qpp.fold_into(&qpp_rx, &mut qpp_folded, |_| 0, |acc, &v| *acc += v);
    qpp.accumulate_assign(&qpp_rx, &mut qpp_acc, |slot, &v| *slot += v);

    empty.fold_into(&empty_rx, &mut empty_acc, |_| 0, |acc, &v| *acc += v);
    empty.accumulate_assign(&empty_rx, &mut empty_acc, |slot, &v| *slot += v);
    empty.accumulate_rows_assign(&empty_rx, 2, &mut empty_acc, |_, _| {});

    black_box((
        &rep_folded,
        &rep_acc,
        &rep_row_acc,
        &keep_folded,
        &keep_acc,
        &keep_row_acc,
        &qpp_folded,
        &qpp_acc,
    ));
    let counted = alloc_count() - before;

    assert_eq!(counted, 0, "fold/accumulate allocated {counted} times");
    assert_eq!(rep_folded, [1002, 2005, 3004, 400_136]);
    assert_eq!(rep_acc, [12, 25, 34, 50]);
    assert_eq!(
        rep_row_acc,
        [2, 20, 200, 5, 50, 500, 4, 40, 400, 10, 100, 1000]
    );
    assert_eq!(keep_folded, [40, 20, -1, -1, 10, 30]);
    assert_eq!(keep_acc, [41, 21, 1, 1, 11, 31]);
    assert_eq!(
        keep_row_acc,
        [17, 18, 13, 14, 10, 10, 10, 10, 11, 12, 15, 16]
    );
    assert_eq!(qpp_folded, [1, 8, 3, 2, 5, 4, 7, 6]);
    assert_eq!(qpp_acc, qpp_folded);
}

fn harq_multi_round_accumulation_never_allocates(r1: &Schedule, r2: &Schedule) {
    let rx_r1 = [10i32, 20, 30, 40];
    let rx_r2 = [4i32, 5, 1, 2, 3];
    let mut scalar_acc = [0i32; 6];

    let row_r1 = [1i32, 10, 2, 20, 3, 30, 4, 40];
    let row_r2 = [4i32, 40, 5, 50, 1, 10, 2, 20, 3, 30];
    let mut row_acc = [0i32; 12];

    let before = alloc_count();
    r1.accumulate_assign(&rx_r1, &mut scalar_acc, |slot, &v| *slot += v);
    r2.accumulate_assign(&rx_r2, &mut scalar_acc, |slot, &v| *slot += v);

    r1.accumulate_rows_assign(&row_r1, 2, &mut row_acc, |dst, src| {
        dst[0] += src[0];
        dst[1] += src[1];
    });
    r2.accumulate_rows_assign(&row_r2, 2, &mut row_acc, |dst, src| {
        dst[0] += src[0];
        dst[1] += src[1];
    });
    black_box((&scalar_acc, &row_acc));
    let counted = alloc_count() - before;

    assert_eq!(counted, 0, "HARQ multi-round allocated {counted} times");
    assert_eq!(scalar_acc, [11, 22, 0, 33, 44, 5]);
    assert_eq!(row_acc, [2, 20, 4, 40, 0, 0, 6, 60, 8, 80, 5, 50]);
}

fn queries_never_allocate(repeated: &Schedule, keep: &Schedule, qpp: &Schedule, empty: &Schedule) {
    let before = alloc_count();
    let rep_meta = (
        repeated.code_len(),
        repeated.tx_len(),
        repeated.tx_to_code().len(),
        repeated.transmitted_count(),
        repeated.omitted_count(),
        repeated.max_multiplicity(),
        repeated.is_injective(),
        repeated.is_surjective(),
        repeated.is_bijective(),
    );
    let f0 = repeated.fibre(0);
    let f1 = repeated.fibre(1);
    let f2 = repeated.fibre(2);
    let f3 = repeated.fibre(3);
    let mults = [
        repeated.multiplicity(0),
        repeated.multiplicity(1),
        repeated.multiplicity(2),
        repeated.multiplicity(3),
    ];

    let keep_meta = (
        keep.transmitted_count(),
        keep.omitted_count(),
        keep.max_multiplicity(),
        keep.is_injective(),
        keep.is_surjective(),
        keep.is_bijective(),
        keep.fibre(2).len(),
        keep.multiplicity(2),
    );
    let qpp_meta = (
        qpp.is_bijective(),
        qpp.fibre(7),
        qpp.multiplicity(7),
        empty.code_len(),
        empty.tx_len(),
        empty.is_bijective(),
        empty.max_multiplicity(),
    );

    black_box((rep_meta, f0, f1, f2, f3, mults, keep_meta, qpp_meta));
    let counted = alloc_count() - before;

    assert_eq!(counted, 0, "structural queries allocated {counted} times");
    assert_eq!(rep_meta, (4, 6, 6, 4, 0, 3, false, true, false));
    assert_eq!(f0, &[1]);
    assert_eq!(f1, &[4]);
    assert_eq!(f2, &[3]);
    assert_eq!(f3, &[0, 2, 5]);
    assert_eq!(mults, [1, 1, 1, 3]);
    assert_eq!(keep_meta, (4, 2, 1, true, false, false, 0, 0));
    assert_eq!(qpp_meta, (true, &[5u32][..], 1, 0, 0, true, 0));
}

#[allow(clippy::too_many_arguments)]
fn shortening_and_binding_never_allocate(
    keep: &Schedule,
    sh_empty0: &Shortening,
    sh_empty4: &Shortening,
    sh_keep: &Shortening,
    sh_conflict: &Shortening,
    sh_multi: &Shortening,
    circ_multi_ok: &Schedule,
    circ_multi_bad: &Schedule,
) {
    let before = alloc_count();
    let empty_meta = (
        sh_empty0.code_len(),
        sh_empty0.count(),
        sh_empty0.is_empty(),
        sh_empty0.indices().len(),
        sh_empty4.contains(0),
        sh_empty4.contains(3),
    );
    let multi_meta = (
        sh_multi.code_len(),
        sh_multi.count(),
        sh_multi.is_empty(),
        sh_multi.indices().len(),
        sh_multi.contains(0),
        sh_multi.contains(2),
        sh_multi.contains(63),
        sh_multi.contains(64),
        sh_multi.contains(128),
        sh_multi.contains(129),
    );

    let bound_keep = sh_keep.bind(keep);
    let bound_conflict = sh_conflict.bind(keep);
    let bound_multi_ok = sh_multi.bind(circ_multi_ok);
    let bound_multi_bad = sh_multi.bind(circ_multi_bad);

    let (keep_classes, keep_counts) = if let Ok(ref b) = bound_keep {
        (
            [
                b.classify(0),
                b.classify(1),
                b.classify(2),
                b.classify(3),
                b.classify(4),
                b.classify(5),
            ],
            (
                b.punctured_count(),
                b.shortened_count(),
                b.schedule().tx_len(),
                b.shortening().count(),
            ),
        )
    } else {
        ([Coordinate::Punctured; 6], (0, 0, 0, 0))
    };

    let multi_counts = if let Ok(ref b) = bound_multi_ok {
        (b.punctured_count(), b.shortened_count(), b.classify(129))
    } else {
        (0, 0, Coordinate::Punctured)
    };

    black_box((
        empty_meta,
        multi_meta,
        &bound_conflict,
        &bound_multi_bad,
        keep_classes,
        keep_counts,
        multi_counts,
    ));
    let counted = alloc_count() - before;

    assert_eq!(counted, 0, "shortening/binding allocated {counted} times");
    assert_eq!(empty_meta, (0, 0, true, 0, false, false));
    assert_eq!(
        multi_meta,
        (130, 4, false, 4, false, true, true, true, false, true)
    );
    assert!(bound_keep.is_ok());
    assert_eq!(
        bound_conflict,
        Err(RateMatchError::ShortenedTransmitted { index: 1 })
    );
    assert!(bound_multi_ok.is_ok());
    assert_eq!(
        bound_multi_bad,
        Err(RateMatchError::ShortenedTransmitted { index: 2 })
    );
    assert_eq!(
        keep_classes,
        [
            Coordinate::Transmitted,
            Coordinate::Transmitted,
            Coordinate::Shortened,
            Coordinate::Punctured,
            Coordinate::Transmitted,
            Coordinate::Transmitted,
        ]
    );
    assert_eq!(keep_counts, (1, 1, 4, 1));
    assert_eq!(multi_counts, (6, 4, Coordinate::Shortened));
}

fn the_counter_observes_a_real_allocation() {
    let mut bytes: Vec<u8> = Vec::new();
    let before = alloc_count();
    for i in 0..10_000u32 {
        bytes.push(black_box(u8::try_from(i & 0xFF).unwrap_or(0)));
    }
    let bytes = black_box(bytes);
    let counted = alloc_count() - before;
    assert_eq!(bytes.len(), 10_000);
    assert!(
        counted > 0,
        "a growing Vec<u8> must allocate; the counter is not working"
    );
}

fn run_compressed_transfers_never_allocate(
    run_bij: &Schedule,
    run_asc_inj: &Schedule,
    run_wrap_inj: &Schedule,
    run_rep: &Schedule,
) {
    let src64 = [7i32; 64];
    let mut tx64 = [0i32; 64];
    let mut rec64 = [0i32; 64];

    let mut tx48 = [0i32; 48];
    let mut rec_asc = [0i32; 64];
    let mut rec_wrap = [0i32; 64];

    let row_src64 = [3i32; 128];
    let mut row_tx64 = [0i32; 128];
    let mut row_rec64 = [0i32; 128];
    let mut row_tx48 = [0i32; 96];
    let mut row_rec_asc = [0i32; 128];
    let mut row_rec_wrap = [0i32; 128];

    let rx160 = [2i32; 160];
    let mut folded = [0i32; 64];
    let mut acc = [1i32; 64];
    let row_rx160 = [5i32; 320];
    let mut row_acc = [0i32; 128];

    let before = alloc_count();
    run_bij.gather_into(&src64, &mut tx64);
    run_bij.scatter_into(&tx64, -1, &mut rec64);
    run_bij.gather_rows_into(&row_src64, 2, &mut row_tx64);
    run_bij.scatter_rows_into(&row_tx64, 2, &[9, 9], &mut row_rec64);

    run_asc_inj.gather_into(&src64, &mut tx48);
    run_asc_inj.scatter_into(&tx48, -1, &mut rec_asc);
    run_asc_inj.gather_rows_into(&row_src64, 2, &mut row_tx48);
    run_asc_inj.scatter_rows_into(&row_tx48, 2, &[9, 9], &mut row_rec_asc);

    run_wrap_inj.gather_into(&src64, &mut tx48);
    run_wrap_inj.scatter_into(&tx48, -1, &mut rec_wrap);
    run_wrap_inj.gather_rows_into(&row_src64, 2, &mut row_tx48);
    run_wrap_inj.scatter_rows_into(&row_tx48, 2, &[9, 9], &mut row_rec_wrap);

    run_rep.fold_into(&rx160, &mut folded, |_| 0, |slot, &v| *slot += v);
    run_rep.accumulate_assign(&rx160, &mut acc, |slot, &v| *slot += v);
    run_rep.accumulate_rows_assign(&row_rx160, 2, &mut row_acc, |dst, src| {
        dst[0] += src[0];
        dst[1] += src[1];
    });

    black_box((
        &rec64,
        &row_rec64,
        &rec_asc,
        &row_rec_asc,
        &rec_wrap,
        &row_rec_wrap,
        &folded,
        &acc,
        &row_acc,
    ));
    let counted = alloc_count() - before;
    assert_eq!(counted, 0, "run-compressed paths allocated {counted} times");
}
