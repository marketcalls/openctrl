//! A program with windows has no terminal of its own, so what it prints would appear nowhere.

use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

/// From now on, what is printed appears in the terminal that started this program. What goes to a file or to another program still
/// goes there, because the system fills only an output that is empty.
///
/// Whoever closes that terminal ends this program with it. So this is only for one that prints something and ends.
pub fn print_where_it_was_started() {
    // SAFETY: takes no pointer. It fails if nobody started this in a terminal, and then nobody waits for an answer in one.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}
