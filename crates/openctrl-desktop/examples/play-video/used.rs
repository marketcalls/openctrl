//! What a program takes from the computer.

use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Used {
    /// Of all threads together.
    pub all: Duration,
    /// Of the thread that asks.
    pub here: Duration,
    pub memory: u64,
}

impl Used {
    pub fn now() -> Option<Used> {
        system::now()
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::Used;
    use std::time::Duration;

    pub fn now() -> Option<Used> {
        // SAFETY: the system fills in these structures, for which zeros are fine.
        unsafe {
            let mut all: libc::rusage = std::mem::zeroed();
            let mut here: libc::timespec = std::mem::zeroed();
            let mut memory: libc::rusage_info_v4 = std::mem::zeroed();
            let is_known = libc::getrusage(libc::RUSAGE_SELF, &raw mut all) == 0
                && libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut here) == 0
                && libc::proc_pid_rusage(
                    libc::getpid(),
                    libc::RUSAGE_INFO_V4,
                    (&raw mut memory).cast(),
                ) == 0;
            let time =
                |it: libc::timeval| Duration::new(it.tv_sec as u64, it.tv_usec as u32 * 1_000);
            is_known.then(|| Used {
                all: time(all.ru_utime) + time(all.ru_stime),
                here: Duration::new(here.tv_sec as u64, here.tv_nsec as u32),
                memory: memory.ri_phys_footprint,
            })
        }
    }
}

#[cfg(target_os = "windows")]
mod system {
    use super::Used;
    use std::time::Duration;
    use windows::Win32::Foundation::{FILETIME, HANDLE};
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadTimes,
    };

    type Times = unsafe fn(
        HANDLE,
        *mut FILETIME,
        *mut FILETIME,
        *mut FILETIME,
        *mut FILETIME,
    ) -> windows::core::Result<()>;

    pub fn now() -> Option<Used> {
        // SAFETY: both handles always mean this process and this thread, and the system fills in a structure of the size it is told.
        unsafe {
            let mut memory = PROCESS_MEMORY_COUNTERS::default();
            let size = size_of_val(&memory) as u32;
            K32GetProcessMemoryInfo(GetCurrentProcess(), &raw mut memory, size)
                .ok()
                .ok()?;
            Some(Used {
                all: taken(GetProcessTimes, GetCurrentProcess())?,
                here: taken(GetThreadTimes, GetCurrentThread())?,
                memory: memory.PagefileUsage as u64,
            })
        }
    }

    fn taken(times: Times, of: HANDLE) -> Option<Duration> {
        let mut all = [FILETIME::default(); 4];
        let [began, ended, kernel, user] = &mut all;
        // SAFETY: there is room for all four.
        unsafe { times(of, began, ended, kernel, user) }.ok()?;
        let parts =
            |it: &FILETIME| u64::from(it.dwHighDateTime) << 32 | u64::from(it.dwLowDateTime);
        Some(Duration::from_nanos((parts(kernel) + parts(user)) * 100))
    }
}
