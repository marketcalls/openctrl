//! The numbers of the looks.

use std::sync::atomic::{AtomicU64, Ordering};

/// Higher every time, and never the same one twice, whichever desktop asks. What a desktop noted about a look is found by this number,
/// and a coding agent still names the controls of a look that an earlier desktop took. With the same number, the notes of another
/// look would count for them.
pub fn next() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}
