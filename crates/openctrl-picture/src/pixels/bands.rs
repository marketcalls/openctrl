//! Shares the work on many pixels among the cores of the computer.

use std::sync::{Mutex, PoisonError};
use std::thread::{Builder, available_parallelism, scope};

/// With less than this, starting another thread costs more than it saves.
const WORTH_A_THREAD: usize = 200_000;
/// More of them wait for the memory and not for each other.
const MOST_THREADS: usize = 8;
/// Small enough that a thread on a slow core does not keep the others waiting at the end.
const BANDS_FOR_EACH: usize = 4;

/// Hands out `data` in bands of whole rows, and comes back when all of them are done. `work` gets the number of its first row and
/// the rows.
pub(crate) fn in_bands<T: Send>(data: &mut [T], row: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    if row == 0 || data.is_empty() {
        return;
    }
    let cores = available_parallelism().map_or(1, usize::from);
    let threads = (data.len() / WORTH_A_THREAD).clamp(1, cores.min(MOST_THREADS));
    if threads == 1 {
        return work(0, data);
    }
    let rows = data.len().div_ceil(row);
    let band = rows.div_ceil(threads * BANDS_FOR_EACH).max(1);
    let bands = Mutex::new(data.chunks_mut(band * row).enumerate());
    let take = || {
        loop {
            let next = bands.lock().unwrap_or_else(PoisonError::into_inner).next();
            let Some((number, rows)) = next else { break };
            work(number * band, rows);
        }
    };
    scope(|scope| {
        for _ in 1..threads {
            // Without another thread this one does its work, too.
            drop(Builder::new().spawn_scoped(scope, take));
        }
        take();
    });
}

#[cfg(test)]
mod tests {
    use super::in_bands;

    #[test]
    fn every_row_gets_its_turn_once() {
        for (rows, row) in [(1, 7), (3, 1), (1_000, 3_000), (700_001, 1)] {
            let mut data = vec![0_usize; rows * row];
            in_bands(&mut data, row, |first, band| {
                for (number, cells) in band.chunks_mut(row).enumerate() {
                    cells.iter_mut().for_each(|cell| *cell += first + number);
                }
            });
            let right = |(number, cells): (usize, &[usize])| cells.iter().all(|n| *n == number);
            assert!(data.chunks(row).enumerate().all(right));
        }
        in_bands(&mut Vec::<u8>::new(), 4, |_, _| unreachable!());
    }
}
