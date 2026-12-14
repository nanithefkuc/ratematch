//! Deterministic allocation-failure tests via a custom `#[global_allocator]`.
//!
//! All scenarios run sequentially inside one `#[test]` function so libtest
//! worker threads never contaminate the thread-local refusal gate.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ratematch::RateMatchError;
use ratematch::interleave::{self, Padding};
use ratematch::schedule::{Schedule, Shortening};

thread_local! {
    // Per-thread gates: `const` initialization avoids lazy TLS allocation
    // hooks that would re-enter the global allocator.
    static FAIL_COUNTDOWN: Cell<Option<usize>> = const { Cell::new(None) };
    static FAIL_EXACT_BYTES: Cell<Option<usize>> = const { Cell::new(None) };
}

fn disarm() {
    let _ = FAIL_COUNTDOWN.try_with(|c| c.set(None));
    let _ = FAIL_EXACT_BYTES.try_with(|c| c.set(None));
}

struct ArmGuard;

impl Drop for ArmGuard {
    fn drop(&mut self) {
        disarm();
    }
}

fn arm_countdown(step: usize) -> ArmGuard {
    FAIL_EXACT_BYTES.with(|c| c.set(None));
    FAIL_COUNTDOWN.with(|c| c.set(Some(step)));
    ArmGuard
}

fn arm_exact_bytes(bytes: usize) -> ArmGuard {
    FAIL_COUNTDOWN.with(|c| c.set(None));
    FAIL_EXACT_BYTES.with(|c| c.set(Some(bytes)));
    ArmGuard
}

fn should_fail(size: usize) -> bool {
    if size == 0 || std::thread::panicking() {
        return false;
    }
    let countdown_hit = FAIL_COUNTDOWN
        .try_with(|cell| match cell.get() {
            Some(0) => {
                cell.set(None);
                true
            }
            Some(left) => {
                cell.set(Some(left - 1));
                false
            }
            None => false,
        })
        .unwrap_or(false);
    if countdown_hit {
        return true;
    }
    FAIL_EXACT_BYTES
        .try_with(|cell| {
            if cell.get() == Some(size) {
                cell.set(None);
                true
            } else {
                false
            }
        })
        .unwrap_or(false)
}

struct FailAlloc;

// SAFETY:
// ALLOCATION CONTRACT
// SINCE: refused requests return `null_mut()` and all non-refused requests
//        forward unchanged `layout`, `ptr`, and `new_size` arguments to `System`.
// THUS: returned pointers, null refusals, and deallocations uphold the
//       `GlobalAlloc` contract.
// THREAD SAFETY & UNWINDING
// SINCE: `FAIL_COUNTDOWN` and `FAIL_EXACT_BYTES` are const-initialized
//        thread-local `Cell`s accessed via `try_with` without allocating,
//        `std::thread::panicking()` suppresses refusal during unwind, and
//        `System` is thread-safe.
// THUS: allocator hooks neither race, re-enter allocation, nor unwind.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for FailAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if should_fail(layout.size()) {
            return core::ptr::null_mut();
        }
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `layout` is the caller-validated `GlobalAlloc::alloc` layout.
        // THUS: forwarding `layout` to `System.alloc` satisfies its contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if should_fail(layout.size()) {
            return core::ptr::null_mut();
        }
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `layout` is the caller-validated `GlobalAlloc::alloc_zeroed` layout.
        // THUS: forwarding `layout` to `System.alloc_zeroed` satisfies its contract.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: every non-null block returned by `FailAlloc` came from `System`
        //        with this identical `layout` (null refusals are never deallocated).
        // THUS: `System.dealloc` receives a live allocation it issued.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if should_fail(new_size) {
            return core::ptr::null_mut();
        }
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `ptr` and `layout` came from `System` per `GlobalAlloc::realloc`
        //        and `new_size` is forwarded unchanged.
        // THUS: forwarding `(ptr, layout, new_size)` to `System.realloc` is sound.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: FailAlloc = FailAlloc;

fn oom_steps<T: core::fmt::Debug>(
    label: &str,
    expected_bytes: &[usize],
    mut build: impl FnMut() -> Result<T, RateMatchError>,
) {
    for (step, &bytes) in expected_bytes.iter().enumerate() {
        let guard = arm_countdown(step);
        let res = build();
        drop(guard);
        assert_eq!(
            res.unwrap_err(),
            RateMatchError::ReserveFailed { bytes },
            "{label} step {step}"
        );
    }

    // Skipping past the final reservation succeeds cleanly.
    let guard = arm_countdown(expected_bytes.len());
    let past_end = build();
    drop(guard);
    assert!(past_end.is_ok(), "{label} should succeed past final step");

    disarm();
    assert!(build().is_ok(), "{label} should succeed while disarmed");
}

fn oom_exact<T: core::fmt::Debug>(
    label: &str,
    bytes: usize,
    mut build: impl FnMut() -> Result<T, RateMatchError>,
) {
    let guard = arm_exact_bytes(bytes);
    let res = build();
    drop(guard);
    assert_eq!(
        res.unwrap_err(),
        RateMatchError::ReserveFailed { bytes },
        "{label} exact {bytes} bytes"
    );
    assert!(build().is_ok(), "{label} should succeed after disarm");
}

#[test]
fn deterministic_oom_reports_exact_reserve_failed() {
    // Schedule constructors.
    oom_steps("from_indices", &[16, 24, 16], || {
        Schedule::from_indices(5, &[0, 2, 4, 1])
    });
    oom_steps("identity", &[28, 28, 32], || Schedule::identity(7));
    oom_steps("keep", &[16, 12, 264, 12], || {
        Schedule::keep(65, &[3, 10, 64])
    });
    oom_steps("drop", &[16, 252, 264, 252, 16], || {
        Schedule::drop(65, &[3, 64])
    });
    oom_steps("identity (run-compressed)", &[64, 64, 68, 8], || {
        Schedule::identity(16)
    });
    oom_steps("permutation", &[12, 12, 16], || {
        Schedule::permutation(&[2, 0, 1])
    });
    oom_steps("repeat", &[48, 16, 48], || Schedule::repeat(3, 4));
    oom_steps("circular", &[8, 48, 44, 48], || {
        Schedule::circular(10, 3, 12, &[1, 7])
    });

    let win_src = Schedule::from_indices(5, &[4, 2, 0, 1, 3]).unwrap();
    oom_steps("window", &[12, 24, 12], || win_src.window(1..4));

    let comp_a = Schedule::from_indices(5, &[4, 1, 2]).unwrap();
    let comp_b = Schedule::from_indices(3, &[2, 0, 2, 1]).unwrap();
    oom_steps("then", &[16, 24, 16], || comp_a.then(&comp_b));

    let bij = Schedule::permutation(&[2, 0, 1, 5, 3, 6, 4]).unwrap();
    oom_steps("inverse", &[28, 28, 32], || bij.inverse());

    let sub_bij = interleave::subblocks(32, &[1, 0]).unwrap();
    oom_steps("inverse (run-compressed)", &[128, 128, 132, 16], || {
        sub_bij.inverse()
    });

    // Shortening constructors and selection.
    oom_steps("Shortening::new", &[24, 12], || {
        Shortening::new(130, &[1, 64, 129])
    });
    let shortening = Shortening::new(10, &[2, 5, 8]).unwrap();
    oom_steps("Shortening::selection", &[28, 44, 28], || {
        shortening.selection()
    });

    // Interleaver constructors.
    oom_steps("rectangular", &[36, 36, 40], || {
        interleave::rectangular(9, 4, Padding::Trailing)
    });
    oom_steps("permuted_columns", &[8, 28, 28, 32], || {
        interleave::permuted_columns(7, &[2, 0, 1], Padding::Leading)
    });
    oom_steps("subblocks", &[8, 36, 36, 40], || {
        interleave::subblocks(9, &[2, 0, 1])
    });
    oom_steps(
        "subblocks (run-compressed)",
        &[8, 128, 128, 132, 16],
        || interleave::subblocks(32, &[1, 0]),
    );
    oom_steps("triangular", &[40, 40, 44], || interleave::triangular(10));
    oom_steps("bit_reversal", &[32, 32, 36], || {
        interleave::bit_reversal(8)
    });
    oom_steps("qpp", &[64, 64, 68], || interleave::qpp(16, 3, 4));

    // Exact byte triggers targeting distinct reservation sizes `(n + 1) * 4`,
    // `words * 8`, and `(len + 1) * 4`.
    oom_exact("from_indices (offsets)", (5 + 1) * 4, || {
        Schedule::from_indices(5, &[0, 2, 4, 1])
    });
    oom_exact("identity (offsets)", (7 + 1) * 4, || Schedule::identity(7));
    oom_exact("Shortening::new (bitset)", 3 * 8, || {
        Shortening::new(130, &[1, 64, 129])
    });
    oom_exact("qpp (offsets)", (16 + 1) * 4, || interleave::qpp(16, 3, 4));
    let mut ldpc_kept = Vec::with_capacity(96);
    for blk in 0..4u32 {
        let base = blk * 32;
        ldpc_kept.extend(base..base + 24);
    }
    oom_exact("keep (runs)", 4 * 8, || Schedule::keep(128, &ldpc_kept));

    // Confirm normal heap allocation is cleanly restored after all OOM gates.
    disarm();
    let mut normal = Vec::with_capacity(64);
    normal.extend_from_slice(&[1u32, 2, 3, 4]);
    assert_eq!(normal, [1, 2, 3, 4]);
}
