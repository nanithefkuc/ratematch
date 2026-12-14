use super::Schedule;
use super::map::Run;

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

const MEDIUM_COPY_CHUNK_BYTES: usize = 2048;
const MEDIUM_COPY_SPLIT_MAX_BYTES: usize = 8192;

#[inline(never)]
fn copy_chunked<T: Copy>(dst: &mut [T], src: &[T], chunk_elems: usize) {
    for (d, s) in dst.chunks_mut(chunk_elems).zip(src.chunks(chunk_elems)) {
        d.copy_from_slice(s);
    }
}

#[inline]
fn copy_run<T: Copy>(dst: &mut [T], src: &[T]) {
    let elem_size = core::mem::size_of::<T>();
    if elem_size > 0 && elem_size <= MEDIUM_COPY_CHUNK_BYTES {
        let chunk_elems = MEDIUM_COPY_CHUNK_BYTES / elem_size;
        let max_split_elems = MEDIUM_COPY_SPLIT_MAX_BYTES / elem_size;
        if dst.len() > chunk_elems && dst.len() <= max_split_elems {
            copy_chunked(dst, src, chunk_elems);
            return;
        }
    }
    dst.copy_from_slice(src);
}

#[inline(never)]
fn gather_runs<T: Copy>(runs: &[Run], source: &[T], mut out_rest: &mut [T]) {
    for run in runs {
        let code_start = run.code_start as usize;
        let len = run.len as usize;
        let (dst, rest) = out_rest.split_at_mut(len);
        copy_run(dst, &source[code_start..code_start + len]);
        out_rest = rest;
    }
    debug_assert!(out_rest.is_empty());
}

#[inline]
fn fill_rows<T: Copy>(dst: &mut [T], stride: usize, fill: &[T]) {
    debug_assert!(!dst.is_empty());
    if stride == 1 {
        dst.fill(fill[0]);
        return;
    }
    let total = dst.len();
    dst[..stride].copy_from_slice(fill);
    let mut filled = stride;
    while filled < total {
        let count = (total - filled).min(filled);
        let (head, tail) = dst.split_at_mut(filled);
        tail[..count].copy_from_slice(&head[..count]);
        filled += count;
    }
}

#[inline]
fn scatter_runs<T: Copy>(runs: &[Run], mut src_rest: &[T], out: &mut [T]) {
    for run in runs {
        let code_start = run.code_start as usize;
        let len = run.len as usize;
        let (src, rest) = src_rest.split_at(len);
        copy_run(&mut out[code_start..code_start + len], src);
        src_rest = rest;
    }
    debug_assert!(src_rest.is_empty());
}

#[inline]
fn scatter_row_runs<T: Copy>(runs: &[Run], stride: usize, mut src_rest: &[T], out: &mut [T]) {
    for run in runs {
        let code_off = run.code_start as usize * stride;
        let elem_len = run.len as usize * stride;
        let (src, rest) = src_rest.split_at(elem_len);
        copy_run(&mut out[code_off..code_off + elem_len], src);
        src_rest = rest;
    }
    debug_assert!(src_rest.is_empty());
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
    #[inline]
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
        let runs = self.runs();
        if !runs.is_empty() {
            gather_runs(runs, source, out);
        } else {
            let (out_chunks, out_rem) = out.as_chunks_mut::<4>();
            let (idx_chunks, idx_rem) = self.tx_to_code().as_chunks::<4>();
            for (dst, idx) in out_chunks.iter_mut().zip(idx_chunks) {
                dst[0] = source[idx[0] as usize];
                dst[1] = source[idx[1] as usize];
                dst[2] = source[idx[2] as usize];
                dst[3] = source[idx[3] as usize];
            }
            for (dst, &code_idx) in out_rem.iter_mut().zip(idx_rem) {
                *dst = source[code_idx as usize];
            }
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
        let runs = self.runs();
        if !runs.is_empty() {
            let mut out_rest = out;
            for run in runs {
                let code_off = run.code_start as usize * stride;
                let elem_len = run.len as usize * stride;
                let (dst, rest) = out_rest.split_at_mut(elem_len);
                copy_run(dst, &source[code_off..code_off + elem_len]);
                out_rest = rest;
            }
            debug_assert!(out_rest.is_empty());
        } else {
            for (dst_row, &code_idx) in out.chunks_exact_mut(stride).zip(self.tx_to_code()) {
                let src_start = code_idx as usize * stride;
                dst_row.copy_from_slice(&source[src_start..src_start + stride]);
            }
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
    #[inline]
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
        let runs = self.runs();
        if !runs.is_empty() {
            if self.is_bijective() {
                scatter_runs(runs, source, out);
            } else if self.runs_ascending() {
                let mut out_pos = 0usize;
                let mut out_rest = out;
                let mut src_rest = source;
                for run in runs {
                    let code_start = run.code_start as usize;
                    let len = run.len as usize;
                    let gap = code_start - out_pos;
                    if gap > 0 {
                        let (gap_slice, after_gap) = out_rest.split_at_mut(gap);
                        gap_slice.fill(fill);
                        out_rest = after_gap;
                    }
                    let (dst_run, after_run) = out_rest.split_at_mut(len);
                    let (src_run, next_src) = src_rest.split_at(len);
                    copy_run(dst_run, src_run);
                    out_rest = after_run;
                    src_rest = next_src;
                    out_pos = code_start + len;
                }
                if !out_rest.is_empty() {
                    out_rest.fill(fill);
                }
                debug_assert!(src_rest.is_empty());
            } else {
                out.fill(fill);
                scatter_runs(runs, source, out);
            }
        } else {
            if !self.is_bijective() {
                out.fill(fill);
            }
            let (src_chunks, src_rem) = source.as_chunks::<4>();
            let (idx_chunks, idx_rem) = self.tx_to_code().as_chunks::<4>();
            for (src, idx) in src_chunks.iter().zip(idx_chunks) {
                out[idx[0] as usize] = src[0];
                out[idx[1] as usize] = src[1];
                out[idx[2] as usize] = src[2];
                out[idx[3] as usize] = src[3];
            }
            for (&src, &code_idx) in src_rem.iter().zip(idx_rem) {
                out[code_idx as usize] = src;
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
        let runs = self.runs();
        if !runs.is_empty() {
            if self.is_bijective() {
                scatter_row_runs(runs, stride, source, out);
            } else if self.runs_ascending() {
                let mut out_pos = 0usize;
                let mut out_rest = out;
                let mut src_rest = source;
                for run in runs {
                    let code_start = run.code_start as usize;
                    let len = run.len as usize;
                    let gap_elems = (code_start - out_pos) * stride;
                    if gap_elems > 0 {
                        let (gap_slice, after_gap) = out_rest.split_at_mut(gap_elems);
                        fill_rows(gap_slice, stride, fill);
                        out_rest = after_gap;
                    }
                    let elem_len = len * stride;
                    let (dst_run, after_run) = out_rest.split_at_mut(elem_len);
                    let (src_run, next_src) = src_rest.split_at(elem_len);
                    copy_run(dst_run, src_run);
                    out_rest = after_run;
                    src_rest = next_src;
                    out_pos = code_start + len;
                }
                if !out_rest.is_empty() {
                    fill_rows(out_rest, stride, fill);
                }
                debug_assert!(src_rest.is_empty());
            } else {
                fill_rows(out, stride, fill);
                scatter_row_runs(runs, stride, source, out);
            }
        } else {
            if !self.is_bijective() {
                fill_rows(out, stride, fill);
            }
            for (src_row, &code_idx) in source.chunks_exact(stride).zip(self.tx_to_code()) {
                let dst_start = code_idx as usize * stride;
                out[dst_start..dst_start + stride].copy_from_slice(src_row);
            }
        }
    }

    #[inline]
    fn accumulate_impl<T, A, U>(&self, source: &[T], acc: &mut [A], mut update: U)
    where
        U: FnMut(&mut A, &T),
    {
        let runs = self.runs();
        if !runs.is_empty() {
            let mut src_rest = source;
            for run in runs {
                let code_start = run.code_start as usize;
                let len = run.len as usize;
                let (src_chunk, rest) = src_rest.split_at(len);
                for (slot, item) in acc[code_start..code_start + len].iter_mut().zip(src_chunk) {
                    update(slot, item);
                }
                src_rest = rest;
            }
            debug_assert!(src_rest.is_empty());
        } else {
            for (&code_idx, item) in self.tx_to_code().iter().zip(source) {
                update(&mut acc[code_idx as usize], item);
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
    #[inline]
    #[track_caller]
    pub fn fold_into<T, A, I, U>(&self, source: &[T], out: &mut [A], mut init: I, update: U)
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
        self.accumulate_impl(source, out, update);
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
    #[inline]
    #[track_caller]
    pub fn accumulate_assign<T, A, U>(&self, source: &[T], acc: &mut [A], update: U)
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
        self.accumulate_impl(source, acc, update);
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
        let runs = self.runs();
        if !runs.is_empty() {
            let mut src_rest = source;
            for run in runs {
                let code_off = run.code_start as usize * stride;
                let elem_len = run.len as usize * stride;
                let (src_chunk, rest) = src_rest.split_at(elem_len);
                for (dst_row, src_row) in acc[code_off..code_off + elem_len]
                    .chunks_exact_mut(stride)
                    .zip(src_chunk.chunks_exact(stride))
                {
                    update(dst_row, src_row);
                }
                src_rest = rest;
            }
            debug_assert!(src_rest.is_empty());
        } else {
            for (&code_idx, src_row) in self.tx_to_code().iter().zip(source.chunks_exact(stride)) {
                let off = code_idx as usize * stride;
                update(&mut acc[off..off + stride], src_row);
            }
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
