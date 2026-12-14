use super::Schedule;

#[track_caller]
fn assert_row_slice_len(
    op: &str,
    slice_name: &str,
    len_name: &str,
    row_count: usize,
    stride: usize,
    actual_len: usize,
) {
    let Some(expected) = row_count.checked_mul(stride) else {
        panic!("{op}: {len_name} {row_count} * stride {stride} overflows usize");
    };
    assert_eq!(
        actual_len, expected,
        "{op}: {slice_name} length {actual_len} does not match {len_name} {row_count} * stride {stride} ({expected})"
    );
}

impl Schedule {
    /// Gathers scalar elements from `source` (`len == code_len()`) into `out`
    /// (`len == tx_len()`) according to `self.tx_to_code()`.
    ///
    /// Allocates zero heap memory and validates all slice lengths before
    /// writing to `out`.
    ///
    /// # Panics
    ///
    /// Panics if `source.len() != self.code_len()` or
    /// `out.len() != self.tx_len()`.
    #[track_caller]
    pub fn gather_into<T: Copy>(&self, source: &[T], out: &mut [T]) {
        let n = self.code_len();
        let m = self.tx_len();
        assert_eq!(
            source.len(),
            n,
            "Schedule::gather_into: source length {} does not match code_len {n}",
            source.len()
        );
        assert_eq!(
            out.len(),
            m,
            "Schedule::gather_into: out length {} does not match tx_len {m}",
            out.len()
        );
        for (dst, &code_idx) in out.iter_mut().zip(self.tx_to_code()) {
            *dst = source[code_idx as usize];
        }
    }

    /// Gathers fixed-stride rows from `source` (`code_len()` rows of length
    /// `stride`) into `out` (`tx_len()` rows of length `stride`).
    ///
    /// Allocates zero heap memory and validates `stride > 0` and both row
    /// buffer lengths before writing to `out`.
    ///
    /// # Panics
    ///
    /// Panics if `stride == 0`, `code_len() * stride` or `tx_len() * stride`
    /// overflows `usize`, `source.len() != self.code_len() * stride`, or
    /// `out.len() != self.tx_len() * stride`.
    #[track_caller]
    pub fn gather_rows_into<T: Copy>(&self, source: &[T], stride: usize, out: &mut [T]) {
        assert!(
            stride > 0,
            "Schedule::gather_rows_into: stride must be nonzero (got 0)"
        );
        assert_row_slice_len(
            "Schedule::gather_rows_into",
            "source",
            "code_len",
            self.code_len(),
            stride,
            source.len(),
        );
        assert_row_slice_len(
            "Schedule::gather_rows_into",
            "out",
            "tx_len",
            self.tx_len(),
            stride,
            out.len(),
        );
        for (dst_row, &code_idx) in out.chunks_exact_mut(stride).zip(self.tx_to_code()) {
            let src_start = code_idx as usize * stride;
            dst_row.copy_from_slice(&source[src_start..src_start + stride]);
        }
    }

    /// Scatters scalar elements from `source` (`len == tx_len()`) into `out`
    /// (`len == code_len()`) for an injective schedule, writing `fill` at
    /// omitted mother coordinates.
    ///
    /// Allocates zero heap memory and validates injectivity and slice lengths
    /// before writing to `out`.
    ///
    /// # Panics
    ///
    /// Panics if `!self.is_injective()`, `source.len() != self.tx_len()`, or
    /// `out.len() != self.code_len()`.
    #[track_caller]
    pub fn scatter_into<T: Copy>(&self, source: &[T], fill: T, out: &mut [T]) {
        assert!(
            self.is_injective(),
            "Schedule::scatter_into: schedule must be injective (max_multiplicity is {})",
            self.max_multiplicity()
        );
        let m = self.tx_len();
        let n = self.code_len();
        assert_eq!(
            source.len(),
            m,
            "Schedule::scatter_into: source length {} does not match tx_len {m}",
            source.len()
        );
        assert_eq!(
            out.len(),
            n,
            "Schedule::scatter_into: out length {} does not match code_len {n}",
            out.len()
        );
        if self.is_bijective() {
            for (&src, &code_idx) in source.iter().zip(self.tx_to_code()) {
                out[code_idx as usize] = src;
            }
        } else {
            for (i, dst) in out.iter_mut().enumerate() {
                if let &[j] = self.fibre(i) {
                    *dst = source[j as usize];
                } else {
                    debug_assert!(self.fibre(i).is_empty());
                    *dst = fill;
                }
            }
        }
    }

    /// Scatters fixed-stride rows from `source` (`tx_len()` rows of length
    /// `stride`) into `out` (`code_len()` rows of length `stride`) for an
    /// injective schedule, copying `fill` (`len == stride`) into omitted rows.
    ///
    /// Allocates zero heap memory and validates injectivity, `stride > 0`,
    /// `fill.len() == stride`, and both row buffer lengths before writing to
    /// `out`.
    ///
    /// # Panics
    ///
    /// Panics if `!self.is_injective()`, `stride == 0`, `fill.len() != stride`,
    /// `tx_len() * stride` or `code_len() * stride` overflows `usize`,
    /// `source.len() != self.tx_len() * stride`, or
    /// `out.len() != self.code_len() * stride`.
    #[track_caller]
    pub fn scatter_rows_into<T: Copy>(
        &self,
        source: &[T],
        stride: usize,
        fill: &[T],
        out: &mut [T],
    ) {
        assert!(
            self.is_injective(),
            "Schedule::scatter_rows_into: schedule must be injective (max_multiplicity is {})",
            self.max_multiplicity()
        );
        assert!(
            stride > 0,
            "Schedule::scatter_rows_into: stride must be nonzero (got 0)"
        );
        assert_row_slice_len(
            "Schedule::scatter_rows_into",
            "source",
            "tx_len",
            self.tx_len(),
            stride,
            source.len(),
        );
        assert_row_slice_len(
            "Schedule::scatter_rows_into",
            "out",
            "code_len",
            self.code_len(),
            stride,
            out.len(),
        );
        assert_eq!(
            fill.len(),
            stride,
            "Schedule::scatter_rows_into: fill length {} does not match stride {stride}",
            fill.len()
        );
        if self.is_bijective() {
            for (src_row, &code_idx) in source.chunks_exact(stride).zip(self.tx_to_code()) {
                let dst_start = code_idx as usize * stride;
                out[dst_start..dst_start + stride].copy_from_slice(src_row);
            }
        } else {
            for (i, dst) in out.chunks_exact_mut(stride).enumerate() {
                if let &[j] = self.fibre(i) {
                    dst.copy_from_slice(&source[j as usize * stride..][..stride]);
                } else {
                    debug_assert!(self.fibre(i).is_empty());
                    dst.copy_from_slice(fill);
                }
            }
        }
    }

    /// Initializes every mother slot `out[i]` via `init(i)` in ascending `i`
    /// order, then folds transmitted observations `source[j]` into
    /// `out[self.tx_to_code()[j]]` via `update(&mut out[i], &source[j])` in
    /// ascending global `j` order.
    ///
    /// Allocates zero heap memory and checks all slice lengths before calling
    /// `init` or `update` or mutating `out`.
    ///
    /// # Panics
    ///
    /// Panics if `source.len() != self.tx_len()` or
    /// `out.len() != self.code_len()`.
    #[track_caller]
    pub fn fold_into<T, A, I, U>(&self, source: &[T], out: &mut [A], mut init: I, mut update: U)
    where
        I: FnMut(usize) -> A,
        U: FnMut(&mut A, &T),
    {
        let m = self.tx_len();
        let n = self.code_len();
        assert_eq!(
            source.len(),
            m,
            "Schedule::fold_into: source length {} does not match tx_len {m}",
            source.len()
        );
        assert_eq!(
            out.len(),
            n,
            "Schedule::fold_into: out length {} does not match code_len {n}",
            out.len()
        );
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = init(i);
        }
        for (&code_idx, item) in self.tx_to_code().iter().zip(source) {
            update(&mut out[code_idx as usize], item);
        }
    }

    /// Accumulates transmitted observations `source[j]` into an existing
    /// mother-domain slice `acc` via `update(&mut acc[i], &source[j])` in
    /// ascending global `j` order.
    ///
    /// Omitted mother coordinates (`multiplicity(i) == 0`) are left untouched.
    /// Allocates zero heap memory and checks all slice lengths before calling
    /// `update` or mutating `acc`.
    ///
    /// # Panics
    ///
    /// Panics if `source.len() != self.tx_len()` or
    /// `acc.len() != self.code_len()`.
    #[track_caller]
    pub fn accumulate_assign<T, A, U>(&self, source: &[T], acc: &mut [A], mut update: U)
    where
        U: FnMut(&mut A, &T),
    {
        let m = self.tx_len();
        let n = self.code_len();
        assert_eq!(
            source.len(),
            m,
            "Schedule::accumulate_assign: source length {} does not match tx_len {m}",
            source.len()
        );
        assert_eq!(
            acc.len(),
            n,
            "Schedule::accumulate_assign: acc length {} does not match code_len {n}",
            acc.len()
        );
        for (&code_idx, item) in self.tx_to_code().iter().zip(source) {
            update(&mut acc[code_idx as usize], item);
        }
    }

    /// Accumulates fixed-stride transmitted rows from `source` (`tx_len()` rows
    /// of length `stride`) into an existing mother-domain buffer `acc`
    /// (`code_len()` rows of length `stride`) in ascending global `j` order.
    ///
    /// Omitted mother rows (`multiplicity(i) == 0`) are left untouched.
    /// Allocates zero heap memory and validates `stride > 0` and both row
    /// buffer lengths before calling `update` or mutating `acc`.
    ///
    /// # Panics
    ///
    /// Panics if `stride == 0`, `tx_len() * stride` or `code_len() * stride`
    /// overflows `usize`, `source.len() != self.tx_len() * stride`, or
    /// `acc.len() != self.code_len() * stride`.
    #[track_caller]
    pub fn accumulate_rows_assign<T, A, U>(
        &self,
        source: &[T],
        stride: usize,
        acc: &mut [A],
        mut update: U,
    ) where
        U: FnMut(&mut [A], &[T]),
    {
        assert!(
            stride > 0,
            "Schedule::accumulate_rows_assign: stride must be nonzero (got 0)"
        );
        assert_row_slice_len(
            "Schedule::accumulate_rows_assign",
            "source",
            "tx_len",
            self.tx_len(),
            stride,
            source.len(),
        );
        assert_row_slice_len(
            "Schedule::accumulate_rows_assign",
            "acc",
            "code_len",
            self.code_len(),
            stride,
            acc.len(),
        );
        for (&code_idx, src_row) in self.tx_to_code().iter().zip(source.chunks_exact(stride)) {
            let off = code_idx as usize * stride;
            update(&mut acc[off..off + stride], src_row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gather_and_scatter_scalar_and_rows() {
        let perm = Schedule::permutation(&[2, 0, 1]).unwrap();
        let src = [10, 20, 30];
        let mut tx = [0; 3];
        perm.gather_into(&src, &mut tx);
        assert_eq!(tx, [30, 10, 20]);

        let mut recovered = [0; 3];
        perm.scatter_into(&tx, -1, &mut recovered);
        assert_eq!(recovered, src);

        let inj = Schedule::keep(4, &[3, 1]).unwrap();
        let mut sparse_out = [0; 4];
        inj.scatter_into(&[77, 88], -1, &mut sparse_out);
        assert_eq!(sparse_out, [-1, 88, -1, 77]);

        let row_src = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut row_tx = [0; 4];
        inj.gather_rows_into(&row_src, 2, &mut row_tx);
        assert_eq!(row_tx, [7, 8, 3, 4]);

        let mut row_out = [0; 8];
        inj.scatter_rows_into(&row_tx, 2, &[9, 9], &mut row_out);
        assert_eq!(row_out, [9, 9, 3, 4, 9, 9, 7, 8]);

        let mut perm_rows_out = [0; 6];
        perm.scatter_rows_into(&[30, 31, 10, 11, 20, 21], 2, &[0, 0], &mut perm_rows_out);
        assert_eq!(perm_rows_out, [10, 11, 20, 21, 30, 31]);
    }

    #[test]
    fn fold_and_accumulate_preserve_exact_order() {
        let s = Schedule::from_indices(4, &[2, 0, 2, 2]).unwrap();
        let rx = [1i32, 2, 3, 4];
        let mut folded = [0i32; 4];
        let mut init_order = [99usize; 4];
        let mut init_pos = 0usize;
        s.fold_into(
            &rx,
            &mut folded,
            |i| {
                init_order[init_pos] = i;
                init_pos += 1;
                (i32::try_from(i).unwrap() + 1) * 100
            },
            |acc, &v| {
                *acc = *acc * 10 + v;
            },
        );
        assert_eq!(init_order, [0, 1, 2, 3]);
        assert_eq!(folded, [1002, 200, 300134, 400]);

        let mut acc = [50, 60, 70, 80];
        s.accumulate_assign(&rx, &mut acc, |slot, &v| *slot += v);
        assert_eq!(acc, [52, 60, 78, 80]);

        let row_rx = [1, 10, 2, 20, 3, 30, 4, 40];
        let mut row_acc = [100, 1000, 200, 2000, 300, 3000, 400, 4000];
        s.accumulate_rows_assign(&row_rx, 2, &mut row_acc, |dst, src| {
            dst[0] += src[0];
            dst[1] += src[1];
        });
        assert_eq!(row_acc, [102, 1020, 200, 2000, 308, 3080, 400, 4000]);
    }

    #[test]
    #[should_panic(expected = "Schedule::scatter_into: schedule must be injective")]
    fn scatter_into_panics_on_non_injective() {
        let s = Schedule::from_indices(2, &[0, 0]).unwrap();
        let mut out = [0; 2];
        s.scatter_into(&[1, 2], 0, &mut out);
    }

    #[test]
    #[should_panic(expected = "Schedule::scatter_rows_into: fill length 1 does not match stride 2")]
    fn scatter_rows_panics_on_bad_fill_even_for_bijection() {
        let s = Schedule::identity(2).unwrap();
        let mut out = [0; 4];
        s.scatter_rows_into(&[1, 2, 3, 4], 2, &[0], &mut out);
    }

    #[test]
    #[should_panic(expected = "Schedule::gather_rows_into: code_len 2 * stride")]
    fn gather_rows_panics_on_stride_overflow() {
        let s = Schedule::identity(2).unwrap();
        let empty = [0i32; 0];
        let mut out = [0i32; 0];
        s.gather_rows_into(&empty, usize::MAX, &mut out);
    }

    #[test]
    #[should_panic(expected = "Schedule::accumulate_rows_assign: stride must be nonzero")]
    fn accumulate_rows_panics_on_zero_stride() {
        let s = Schedule::identity(1).unwrap();
        let empty = [0i32; 0];
        let mut acc = [0i32; 0];
        s.accumulate_rows_assign(&empty, 0, &mut acc, |_, _| {});
    }
}
