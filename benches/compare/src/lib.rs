//! Permissive competitor adapters and bit-exact verification for `ratematch`.

#![deny(unsafe_code)]

use std::ffi::c_void;
use std::ptr::NonNull;

use comnum_fec::interleaving::Interleaver as ComnumInterleaver;
use comnum_fec::puncture::BitSelection as ComnumBitSelection;
use pccc::Interleaver as PcccInterleaver;
use ratematch::interleave::{self, Padding};
use ratematch::schedule::Schedule;

pub const RATEMATCH_VERSION: &str = env!("RATEMATCH_VERSION");
pub const AFF3CT_REVISION: &str = env!("AFF3CT_REVISION");
pub const MIPP_REVISION: &str = env!("MIPP_REVISION");

pub const SIZES: [usize; 3] = [256, 1024, 4096];
pub const ROW_CODE_LEN: usize = 1024;
pub const ROW_STRIDES: [usize; 3] = [4, 16, 64];

#[allow(unsafe_code)]
unsafe extern "C" {
    fn ratematch_aff3ct_build_lte(len: usize, out_lut: *mut u32) -> usize;
    fn ratematch_aff3ct_build_row_col(len: usize, cols: usize, out_lut: *mut u32) -> usize;
    fn ratematch_aff3ct_itl_lte_new(len: usize, stride: usize) -> *mut c_void;
    fn ratematch_aff3ct_itl_free(state: *mut c_void);
    fn ratematch_aff3ct_itl_interleave_f32(state: *mut c_void, nat: *const f32, itl: *mut f32);
    fn ratematch_aff3ct_itl_deinterleave_f32(state: *mut c_void, itl: *const f32, nat: *mut f32);
    fn ratematch_aff3ct_itl_interleave_rows_f32(state: *mut c_void, nat: *const f32, itl: *mut f32);
    fn ratematch_aff3ct_punc_ldpc_new(
        k: usize,
        n: usize,
        n_cw: usize,
        pattern: *const u8,
        pattern_len: usize,
    ) -> *mut c_void;
    fn ratematch_aff3ct_punc_ldpc_free(punc: *mut c_void);
    fn ratematch_aff3ct_punc_ldpc_puncture_i32(punc: *mut c_void, x_n1: *const i32, x_n2: *mut i32);
    fn ratematch_aff3ct_punc_ldpc_depuncture_f32(
        punc: *mut c_void,
        y_n1: *const f32,
        y_n2: *mut f32,
    );
}

/// Owned C++ AFF3CT LTE interleaver (`Interleaver_core_LTE` + `module::Interleaver`).
pub struct Aff3ctInterleaver {
    raw: NonNull<c_void>,
    len: usize,
    stride: usize,
}

impl Aff3ctInterleaver {
    #[allow(unsafe_code)]
    #[must_use]
    pub fn new_lte(len: usize, stride: usize) -> Self {
        assert!(len > 0, "AFF3CT interleaver length must be positive");
        assert!(stride > 0, "AFF3CT interleaver stride must be positive");
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `len > 0` and `stride > 0` are asserted above, matching `Interleaver_core_LTE`
        // and `set_n_frames` preconditions.
        // THUS: `ratematch_aff3ct_itl_lte_new` allocates and returns an owned C++ state pointer
        // (checked non-null via `NonNull::new`).
        let ptr = unsafe { ratematch_aff3ct_itl_lte_new(len, stride) };
        let raw = NonNull::new(ptr).expect("AFF3CT interleaver allocation succeeded");
        Self { raw, len, stride }
    }

    #[allow(unsafe_code)]
    #[inline]
    pub fn interleave_f32(&mut self, nat: &[f32], itl: &mut [f32]) {
        assert_eq!(self.stride, 1);
        assert_eq!(nat.len(), self.len);
        assert_eq!(itl.len(), self.len);
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `self.raw` is a live `Aff3ctInterleaverState` with `len == self.len` and
        // `stride == 1`, and `nat.len() == itl.len() == self.len` are asserted above.
        // THUS: reading `nat[0..len]` and writing `itl[0..len]` inside C++ `interleave` stays
        // strictly in bounds.
        //
        // ALIASING
        // SINCE: `nat` (`&[f32]`) and `itl` (`&mut [f32]`) are non-overlapping Rust borrows and
        // `&mut self` grants exclusive access to `self.raw`.
        // THUS: no aliasing violation occurs across the FFI boundary.
        unsafe {
            ratematch_aff3ct_itl_interleave_f32(self.raw.as_ptr(), nat.as_ptr(), itl.as_mut_ptr());
        }
    }

    #[allow(unsafe_code)]
    #[inline]
    pub fn deinterleave_f32(&mut self, itl: &[f32], nat: &mut [f32]) {
        assert_eq!(self.stride, 1);
        assert_eq!(itl.len(), self.len);
        assert_eq!(nat.len(), self.len);
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `self.raw` is a live `Aff3ctInterleaverState` with `stride == 1`, and both
        // `itl.len() == self.len` and `nat.len() == self.len` are asserted above.
        // THUS: reading `itl[0..len]` and writing `nat[0..len]` inside C++ `deinterleave` stays
        // strictly in bounds.
        //
        // ALIASING
        // SINCE: `itl` (`&[f32]`), `nat` (`&mut [f32]`), and `&mut self` are pairwise disjoint.
        // THUS: no aliasing violation occurs across the FFI boundary.
        unsafe {
            ratematch_aff3ct_itl_deinterleave_f32(
                self.raw.as_ptr(),
                itl.as_ptr(),
                nat.as_mut_ptr(),
            );
        }
    }

    #[allow(unsafe_code)]
    #[inline]
    pub fn interleave_rows_f32(&mut self, nat: &[f32], itl: &mut [f32]) {
        let expected = self.len * self.stride;
        assert_eq!(nat.len(), expected);
        assert_eq!(itl.len(), expected);
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `self.raw` was constructed with `(self.len, self.stride)` and both `nat.len()`
        // and `itl.len()` are asserted equal to `self.len * self.stride`.
        // THUS: C++ `interleave_reordering` reads and writes within `0..self.len * self.stride`.
        //
        // ALIASING
        // SINCE: `nat` (`&[f32]`), `itl` (`&mut [f32]`), and `&mut self` are pairwise disjoint.
        // THUS: no aliasing violation occurs across the FFI boundary.
        unsafe {
            ratematch_aff3ct_itl_interleave_rows_f32(
                self.raw.as_ptr(),
                nat.as_ptr(),
                itl.as_mut_ptr(),
            );
        }
    }
}

impl Drop for Aff3ctInterleaver {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `self.raw` was created by `ratematch_aff3ct_itl_lte_new` and `Drop` runs at most
        // once when `Aff3ctInterleaver` goes out of scope.
        // THUS: freeing `self.raw` once via `ratematch_aff3ct_itl_free` is valid and non-double-free.
        unsafe { ratematch_aff3ct_itl_free(self.raw.as_ptr()) };
    }
}

/// Owned C++ AFF3CT `module::Puncturer_LDPC<int32_t, float>` handle.
pub struct Aff3ctPuncturerLdpc {
    raw: NonNull<c_void>,
    n: usize,
    n_cw: usize,
}

impl Aff3ctPuncturerLdpc {
    #[allow(unsafe_code)]
    #[must_use]
    pub fn new(k: usize, n: usize, n_cw: usize, pattern: &[u8]) -> Self {
        assert!(!pattern.is_empty());
        assert!(k > 0 && k <= n && n <= n_cw);
        assert_eq!(n_cw % pattern.len(), 0);
        let z = n_cw / pattern.len();
        let kept_blocks = pattern.iter().filter(|&&b| b != 0).count();
        assert_eq!(n, z * kept_blocks);
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `pattern.as_ptr()` is valid for `pattern.len()` bytes and all `Puncturer_LDPC`
        // constructor invariants (`0 < k <= n <= n_cw`, `n_cw % pattern.len() == 0`, `n == z * kept`)
        // are asserted above.
        // THUS: `ratematch_aff3ct_punc_ldpc_new` reads `pattern[0..pattern.len()]` safely and
        // returns an owned handle (checked non-null via `NonNull::new`).
        let ptr =
            unsafe { ratematch_aff3ct_punc_ldpc_new(k, n, n_cw, pattern.as_ptr(), pattern.len()) };
        let raw = NonNull::new(ptr).expect("AFF3CT Puncturer_LDPC allocation succeeded");
        Self { raw, n, n_cw }
    }

    #[allow(unsafe_code)]
    #[inline]
    pub fn puncture_i32(&mut self, x_n1: &[i32], x_n2: &mut [i32]) {
        assert_eq!(x_n1.len(), self.n_cw);
        assert_eq!(x_n2.len(), self.n);
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `x_n1.len() == self.n_cw` and `x_n2.len() == self.n` are asserted above.
        // THUS: `Puncturer_LDPC::puncture` reads within `x_n1[0..n_cw]` and writes within
        // `x_n2[0..n]`.
        //
        // ALIASING
        // SINCE: `x_n1` (`&[i32]`), `x_n2` (`&mut [i32]`), and `&mut self` are pairwise disjoint.
        // THUS: no aliasing violation occurs across the FFI boundary.
        unsafe {
            ratematch_aff3ct_punc_ldpc_puncture_i32(
                self.raw.as_ptr(),
                x_n1.as_ptr(),
                x_n2.as_mut_ptr(),
            );
        }
    }

    #[allow(unsafe_code)]
    #[inline]
    pub fn depuncture_f32(&mut self, y_n1: &[f32], y_n2: &mut [f32]) {
        assert_eq!(y_n1.len(), self.n);
        assert_eq!(y_n2.len(), self.n_cw);
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `y_n1.len() == self.n` and `y_n2.len() == self.n_cw` are asserted above.
        // THUS: `Puncturer_LDPC::depuncture` reads within `y_n1[0..n]` and writes within
        // `y_n2[0..n_cw]`.
        //
        // ALIASING
        // SINCE: `y_n1` (`&[f32]`), `y_n2` (`&mut [f32]`), and `&mut self` are pairwise disjoint.
        // THUS: no aliasing violation occurs across the FFI boundary.
        unsafe {
            ratematch_aff3ct_punc_ldpc_depuncture_f32(
                self.raw.as_ptr(),
                y_n1.as_ptr(),
                y_n2.as_mut_ptr(),
            );
        }
    }
}

impl Drop for Aff3ctPuncturerLdpc {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY:
        // MEMORY VALIDITY
        // SINCE: `self.raw` was allocated by `ratematch_aff3ct_punc_ldpc_new` and `Drop` runs at
        // most once.
        // THUS: freeing `self.raw` once via `ratematch_aff3ct_punc_ldpc_free` is valid.
        unsafe { ratematch_aff3ct_punc_ldpc_free(self.raw.as_ptr()) };
    }
}

#[allow(unsafe_code)]
#[inline]
#[must_use]
pub fn aff3ct_build_lte(len: usize, out_lut: Option<&mut [u32]>) -> usize {
    assert!(len > 0);
    let ptr = match out_lut {
        Some(buf) => {
            assert_eq!(buf.len(), len);
            buf.as_mut_ptr()
        }
        None => std::ptr::null_mut(),
    };
    // SAFETY:
    // MEMORY VALIDITY
    // SINCE: `ptr` is either null (skipping the write in C++) or points to a `&mut [u32]` buffer
    // asserted to have length `len`, matching `Interleaver_core_LTE::get_lut().size()`.
    // THUS: C++ writes at most `len` `u32` elements into a valid exclusively borrowed buffer.
    unsafe { ratematch_aff3ct_build_lte(len, ptr) }
}

#[allow(unsafe_code)]
#[inline]
#[must_use]
pub fn aff3ct_build_row_col(len: usize, cols: usize, out_lut: Option<&mut [u32]>) -> usize {
    assert!(len > 0 && cols > 0 && len.is_multiple_of(cols));
    let ptr = match out_lut {
        Some(buf) => {
            assert_eq!(buf.len(), len);
            buf.as_mut_ptr()
        }
        None => std::ptr::null_mut(),
    };
    // SAFETY:
    // MEMORY VALIDITY
    // SINCE: `len > 0`, `cols > 0`, `len % cols == 0` satisfy `Interleaver_core_row_column`, and
    // `ptr` is either null or a `&mut [u32]` of length `len`.
    // THUS: C++ writes at most `len` `u32` elements into a valid exclusively borrowed buffer.
    unsafe { ratematch_aff3ct_build_row_col(len, cols, ptr) }
}

/// 3GPP TS 36.212 Table 5.1.3-3 LTE QPP `(f1, f2)` parameters for benchmark sizes.
#[must_use]
pub fn lte_qpp_params(len: usize) -> (u32, u32) {
    match len {
        256 => (15, 32),
        1024 => (31, 64),
        4096 => (31, 64),
        _ => panic!("unsupported LTE QPP size {len}"),
    }
}

#[must_use]
pub fn make_f32(len: usize, seed: u64) -> Vec<f32> {
    (0..len)
        .map(|i| (((i as u64 * 29 + seed) % 241) as f32 - 120.0) * 0.125)
        .collect()
}

#[must_use]
pub fn make_f64(len: usize, seed: u64) -> Vec<f64> {
    (0..len)
        .map(|i| (((i as u64 * 29 + seed) % 241) as f64 - 120.0) * 0.125)
        .collect()
}

#[must_use]
pub fn make_i32(len: usize, seed: u64) -> Vec<i32> {
    (0..len)
        .map(|i| (((i as u64 * 17 + seed) % 10_001) as i32) - 5_000)
        .collect()
}

#[must_use]
pub fn make_skip_prefix(n: usize) -> Vec<u32> {
    let count = u32::try_from(n / 16).expect("skip prefix fits in u32");
    (0..count).collect()
}

/// Rate-3/4 block-aligned LDPC puncturing pattern (16 lifting blocks, keeping 12).
#[must_use]
pub fn ldpc_puncture_pattern_16() -> [u8; 16] {
    [1, 1, 1, 0, 1, 1, 1, 0, 1, 1, 1, 0, 1, 1, 1, 0]
}

/// Kept mother indices matching `ldpc_puncture_pattern_16()` with lifting `z = n / 16`.
#[must_use]
pub fn ldpc_kept_indices(n: usize) -> Vec<u32> {
    let pattern = ldpc_puncture_pattern_16();
    assert_eq!(n % pattern.len(), 0);
    let z = n / pattern.len();
    let mut kept = Vec::with_capacity((n * 3) / 4);
    for (block, &flag) in pattern.iter().enumerate() {
        if flag != 0 {
            let base = block * z;
            for offset in 0..z {
                kept.push(u32::try_from(base + offset).expect("index fits in u32"));
            }
        }
    }
    kept
}

fn assert_f32_bits_eq(a: &[f32], b: &[f32], ctx: &str) {
    assert_eq!(a.len(), b.len(), "{ctx}: length mismatch");
    for (idx, (&x, &y)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(
            x.to_bits(),
            y.to_bits(),
            "{ctx}: f32 bit mismatch at {idx}: {x} vs {y}"
        );
    }
}

fn assert_f64_bits_eq(a: &[f64], b: &[f64], ctx: &str) {
    assert_eq!(a.len(), b.len(), "{ctx}: length mismatch");
    for (idx, (&x, &y)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(
            x.to_bits(),
            y.to_bits(),
            "{ctx}: f64 bit mismatch at {idx}: {x} vs {y}"
        );
    }
}

/// Summary of verified sizes and strides across all competitor arms.
#[derive(Debug)]
pub struct VerificationReport {
    pub sizes_verified: Vec<usize>,
    pub strides_verified: Vec<usize>,
}

/// Verify bit-exact equivalence across `ratematch`, `aff3ct`, `comnum_fec`,
/// and `pccc` on every compared operation before timing starts.
pub fn verify_all() -> VerificationReport {
    let pattern = ldpc_puncture_pattern_16();

    for &n in &SIZES {
        let (f1, f2) = lte_qpp_params(n);
        let qpp_sched = interleave::qpp(n, f1, f2).unwrap();
        let rect_sched = interleave::rectangular(n, 32, Padding::Trailing).unwrap();

        // 1a. LTE QPP LUT equality across ratematch, aff3ct, and comnum_fec.
        let mut aff_qpp_lut = vec![0u32; n];
        assert_eq!(aff3ct_build_lte(n, Some(&mut aff_qpp_lut)), n);
        assert_eq!(
            qpp_sched.tx_to_code(),
            aff_qpp_lut.as_slice(),
            "QPP LUT mismatch vs aff3ct at n={n}"
        );

        let comnum_qpp = ComnumInterleaver::qpp(n, f1 as usize, f2 as usize).unwrap();
        let comnum_qpp_u32: Vec<u32> = comnum_qpp.perm().iter().map(|&x| x as u32).collect();
        assert_eq!(
            qpp_sched.tx_to_code(),
            comnum_qpp_u32.as_slice(),
            "QPP LUT mismatch vs comnum_fec at n={n}"
        );

        // 1b. Rectangular 32-col LUT equality across ratematch, aff3ct, and comnum_fec.
        let mut aff_rc_lut = vec![0u32; n];
        assert_eq!(aff3ct_build_row_col(n, 32, Some(&mut aff_rc_lut)), n);
        assert_eq!(
            rect_sched.tx_to_code(),
            aff_rc_lut.as_slice(),
            "row-col LUT mismatch vs aff3ct at n={n}"
        );

        let comnum_rect = ComnumInterleaver::block(n / 32, 32);
        let comnum_rect_u32: Vec<u32> = comnum_rect.perm().iter().map(|&x| x as u32).collect();
        assert_eq!(
            rect_sched.tx_to_code(),
            comnum_rect_u32.as_slice(),
            "row-col LUT mismatch vs comnum_fec at n={n}"
        );

        // 2. Scalar forward gather (QPP bijection f32): ratematch, aff3ct, pccc, comnum_fec.
        let src_f32 = make_f32(n, 17);
        let perm_usize: Vec<usize> = qpp_sched.tx_to_code().iter().map(|&x| x as usize).collect();
        let pccc_itl = PcccInterleaver::new(&perm_usize).unwrap();
        let mut aff_itl = Aff3ctInterleaver::new_lte(n, 1);

        let mut rm_itl_out = vec![0.0f32; n];
        let mut aff_itl_out = vec![0.0f32; n];
        let mut pccc_itl_out = Vec::with_capacity(n);

        qpp_sched.gather_into(&src_f32, &mut rm_itl_out);
        aff_itl.interleave_f32(&src_f32, &mut aff_itl_out);
        pccc_itl.interleave(&src_f32, &mut pccc_itl_out).unwrap();
        let comnum_itl_out = comnum_qpp.interleave(&src_f32);

        assert_f32_bits_eq(&rm_itl_out, &aff_itl_out, "qpp gather aff3ct");
        assert_f32_bits_eq(&rm_itl_out, &pccc_itl_out, "qpp gather pccc");
        assert_f32_bits_eq(&rm_itl_out, &comnum_itl_out, "qpp gather comnum_fec");

        // 3. Reverse bijection scatter / deinterleave (QPP f32): ratematch, aff3ct, pccc, comnum_fec.
        let mut rm_deint_out = vec![0.0f32; n];
        let mut aff_deint_out = vec![0.0f32; n];
        let mut pccc_deint_out = Vec::with_capacity(n);

        qpp_sched.scatter_into(&rm_itl_out, 0.0f32, &mut rm_deint_out);
        aff_itl.deinterleave_f32(&rm_itl_out, &mut aff_deint_out);
        pccc_itl
            .deinterleave(&rm_itl_out, &mut pccc_deint_out)
            .unwrap();
        let comnum_deint_out = comnum_qpp.deinterleave(&rm_itl_out);

        assert_f32_bits_eq(&rm_deint_out, &src_f32, "qpp roundtrip");
        assert_f32_bits_eq(&rm_deint_out, &aff_deint_out, "qpp deinterleave aff3ct");
        assert_f32_bits_eq(&rm_deint_out, &pccc_deint_out, "qpp deinterleave pccc");
        assert_f32_bits_eq(
            &rm_deint_out,
            &comnum_deint_out,
            "qpp deinterleave comnum_fec",
        );

        // 4. LDPC block puncturing & depuncturing: ratematch vs aff3ct Puncturer_LDPC.
        let kept = ldpc_kept_indices(n);
        let kept_len = kept.len();
        let keep_sched = Schedule::keep(n, &kept).unwrap();
        let mut aff_punc = Aff3ctPuncturerLdpc::new(kept_len / 2, kept_len, n, &pattern);

        let src_i32 = make_i32(n, 31);
        let mut rm_punc_i32 = vec![0i32; kept_len];
        let mut aff_punc_i32 = vec![0i32; kept_len];
        keep_sched.gather_into(&src_i32, &mut rm_punc_i32);
        aff_punc.puncture_i32(&src_i32, &mut aff_punc_i32);
        assert_eq!(rm_punc_i32, aff_punc_i32, "LDPC puncture mismatch at n={n}");

        let rx_punc_f32 = make_f32(kept_len, 41);
        let mut rm_depunc_f32 = vec![0.0f32; n];
        let mut aff_depunc_f32 = vec![0.0f32; n];
        keep_sched.scatter_into(&rx_punc_f32, 0.0f32, &mut rm_depunc_f32);
        aff_punc.depuncture_f32(&rx_punc_f32, &mut aff_depunc_f32);
        assert_f32_bits_eq(&rm_depunc_f32, &aff_depunc_f32, "LDPC depuncture aff3ct");

        // 5. Circular selection & repeated fold: ratematch vs comnum_fec BitSelection.
        let skip = make_skip_prefix(n);
        let circ_punc = Schedule::circular(n, n / 8, (n * 3) / 4, &skip).unwrap();
        let comnum_sel_punc = ComnumBitSelection::new(
            circ_punc.tx_to_code().iter().map(|&x| x as usize).collect(),
            n,
        )
        .unwrap();
        let mut rm_circ_out = vec![0.0f32; circ_punc.tx_len()];
        circ_punc.gather_into(&src_f32, &mut rm_circ_out);
        let comnum_circ_out = comnum_sel_punc.select(&src_f32).unwrap();
        assert_f32_bits_eq(&rm_circ_out, &comnum_circ_out, "circular select comnum_fec");

        let circ_rep = Schedule::circular(n, n / 8, n * 2, &skip).unwrap();
        let comnum_sel_rep = ComnumBitSelection::new(
            circ_rep.tx_to_code().iter().map(|&x| x as usize).collect(),
            n,
        )
        .unwrap();
        let rx_rep_f64 = make_f64(circ_rep.tx_len(), 59);
        let mut rm_fold_f64 = vec![0.0f64; n];
        let mut comnum_fold_f64 = vec![0.0f64; n];
        circ_rep.fold_into(
            &rx_rep_f64,
            &mut rm_fold_f64,
            |_| 0.0f64,
            |acc, &v| *acc += v,
        );
        comnum_sel_rep
            .accumulate_into(&rx_rep_f64, &mut comnum_fold_f64)
            .unwrap();
        assert_f64_bits_eq(&rm_fold_f64, &comnum_fold_f64, "circular fold comnum_fec");
    }

    // 6. Fixed-stride row gather: ratematch::gather_rows_into vs aff3ct interleave_reordering.
    let (f1, f2) = lte_qpp_params(ROW_CODE_LEN);
    let qpp_1024 = interleave::qpp(ROW_CODE_LEN, f1, f2).unwrap();
    for &stride in &ROW_STRIDES {
        let src_rows = make_f32(ROW_CODE_LEN * stride, 101);
        let mut rm_rows = vec![0.0f32; ROW_CODE_LEN * stride];
        let mut aff_rows = vec![0.0f32; ROW_CODE_LEN * stride];
        let mut aff_itl = Aff3ctInterleaver::new_lte(ROW_CODE_LEN, stride);

        qpp_1024.gather_rows_into(&src_rows, stride, &mut rm_rows);
        aff_itl.interleave_rows_f32(&src_rows, &mut aff_rows);
        assert_f32_bits_eq(&rm_rows, &aff_rows, "row gather aff3ct");
    }

    VerificationReport {
        sizes_verified: SIZES.to_vec(),
        strides_verified: ROW_STRIDES.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_competitors_bit_exact() {
        let report = verify_all();
        assert_eq!(report.sizes_verified, SIZES);
        assert_eq!(report.strides_verified, ROW_STRIDES);
    }
}
