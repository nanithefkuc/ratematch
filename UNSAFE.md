# `ratematch` Unsafe Residue Ledger

The `ratematch` library target (`src/lib.rs`) carries `#![forbid(unsafe_code)]`
and contains **zero** `unsafe` code.

The only `unsafe` blocks in this repository live in isolated integration-test
global allocator harnesses and the standalone unpublished C++ FFI comparison
bridge (`benches/compare/`). Each item carries per-item `#[allow(unsafe_code)]`
and an adjacent `SINCE–THUS` safety proof (`RULES.md` `K1`):

| Where | Why unsafe remains |
| --- | --- |
| `tests/zero_alloc.rs`: `Counting` (`GlobalAlloc` impl: `alloc`, `alloc_zeroed`, `dealloc`, `realloc`) | Integration-test process-wide allocation counter delegating unchanged layouts and pointers to `std::alloc::System`. |
| `tests/oom.rs`: `FailAlloc` (`GlobalAlloc` impl: `alloc`, `alloc_zeroed`, `dealloc`, `realloc`) | Integration-test deterministic OOM injector returning null when armed on the test thread and otherwise delegating to `std::alloc::System`. |
| `benches/compare/src/lib.rs`: `extern "C"` FFI decls, `Aff3ctInterleaver::{new_lte, interleave_f32, deinterleave_f32, interleave_rows_f32, Drop}`, `Aff3ctPuncturerLdpc::{new, puncture_i32, depuncture_f32, Drop}`, `aff3ct_build_lte`, `aff3ct_build_row_col` | Benchmark-only C ABI wrappers for pinned AFF3CT `v4.8.0` interleaver and LDPC puncturer routines; require asserted lengths/strides, owned `NonNull` C++ handles, and disjoint Rust slice borrows. |
