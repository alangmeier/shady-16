//! Splits work on an image into bands of rows and runs them on several threads.

use std::sync::{Mutex, PoisonError};
use std::thread;

/// Starting a thread costs about as much as simple work on this many values.
const MIN_VALUES_PER_THREAD: usize = 32 * 1024;
/// More bands than threads, so a thread that is slowed down holds up the others less.
const BANDS_PER_THREAD: usize = 4;

/// Calls `f(first_row, band)` for bands of whole rows that together cover `out` exactly once.
/// `width` is the length of a row.
///
/// Uses up to `threads` threads, the calling one included, and fewer for small images. `f` must
/// compute each row independently of the others, so the split never shows in the result.
pub(crate) fn for_each_band<T: Send>(
    out: &mut [T],
    width: usize,
    threads: usize,
    f: impl Fn(usize, &mut [T]) + Sync,
) {
    if out.is_empty() || width == 0 {
        return;
    }
    let rows = out.len().div_ceil(width);
    let threads = threads.min(out.len() / MIN_VALUES_PER_THREAD).min(rows);
    if threads <= 1 {
        return f(0, out);
    }

    let band_rows = rows.div_ceil(threads * BANDS_PER_THREAD);
    let bands = Mutex::new(out.chunks_mut(band_rows * width).enumerate());
    let work = || loop {
        // A statement of its own, so the lock is released before the work starts.
        let next = bands.lock().unwrap_or_else(PoisonError::into_inner).next();
        let Some((i, band)) = next else { break };
        f(i * band_rows, band);
    };
    thread::scope(|scope| {
        for _ in 1..threads {
            // Without another thread (a container's limit, WebAssembly), the running ones do it all.
            if thread::Builder::new().spawn_scoped(scope, work).is_err() {
                break;
            }
        }
        work();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    /// Adds each row's number plus one, so a row that is skipped or done twice shows.
    fn number_rows(width: usize, rows: usize, threads: usize) {
        let mut out = vec![0; width * rows];
        for_each_band(&mut out, width, threads, |first_row, band| {
            assert_eq!(band.len() % width, 0);
            for (i, row) in band.chunks_mut(width).enumerate() {
                row.iter_mut().for_each(|v| *v += first_row + i + 1);
            }
        });
        for (y, row) in out.chunks(width).enumerate() {
            assert!(
                row.iter().all(|&v| v == y + 1),
                "row {y} of {width}x{rows}, {threads} threads"
            );
        }
    }

    #[test]
    fn covers_every_row_exactly_once() {
        let sizes = [
            (1, 1),
            (1, 7),
            (7, 1),
            (101, 3),
            (997, 331),
            (1, 300_001),
            (100_003, 3),
            (300_001, 1),
        ];
        for (width, rows) in sizes {
            for threads in [0, 1, 2, 3, 7, 64, usize::MAX] {
                number_rows(width, rows, threads);
            }
        }
    }

    #[test]
    fn empty_images_are_fine() {
        let f = |_: usize, _: &mut [u8]| panic!("nothing to do");
        for_each_band(&mut [], 0, 4, f);
        for_each_band(&mut [], 5, 4, f);
    }

    /// How many threads work on an image, waiting a while for `expected` of them to show up.
    fn threads_used(width: usize, rows: usize, threads: usize, expected: usize) -> usize {
        let seen = Mutex::new(HashSet::new());
        let deadline = Instant::now() + Duration::from_secs(10);
        for_each_band(&mut vec![0u8; width * rows], width, threads, |_, _| {
            seen.lock().unwrap().insert(thread::current().id());
            while seen.lock().unwrap().len() < expected && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(1));
            }
        });
        seen.into_inner().unwrap().len()
    }

    #[test]
    fn large_images_use_all_threads_and_small_ones_only_the_caller() {
        assert_eq!(threads_used(1000, 1000, 3, 3), 3);
        assert_eq!(threads_used(1000, 1000, 1, 1), 1);
        assert_eq!(threads_used(1000, 1000, 0, 1), 1);
        assert_eq!(threads_used(200, 200, 64, 1), 1);
    }
}
