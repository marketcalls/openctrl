//! Memory and processor time of another process.

use mach2::mach_time::{mach_timebase_info, mach_timebase_info_data_t};
use std::time::{Duration, Instant};
use std::{io, thread};

/// What a process uses at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Usage {
    /// The memory the system counts against this process, as Activity Monitor shows it.
    pub footprint_bytes: u64,
    /// Processor time since the process started, over all its threads.
    pub cpu: Duration,
}

/// What a process used while nothing happened.
#[derive(Clone, Copy, Debug)]
pub struct Idle {
    pub max_footprint_mb: f64,
    /// 100 means one core was busy all the time.
    pub cpu_percent: f64,
}

/// Reads what a process uses right now.
pub fn usage(pid: u32) -> io::Result<Usage> {
    let pid = libc::pid_t::try_from(pid)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "not a process number"))?;
    // SAFETY: plain numbers, for which all zeros is a valid value.
    let mut info: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    // SAFETY: the buffer has the layout that the flavor asks for and outlives the call.
    let result = unsafe {
        libc::proc_pid_rusage(
            pid,
            libc::RUSAGE_INFO_V4,
            (&raw mut info).cast::<libc::rusage_info_t>(),
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Usage {
        footprint_bytes: info.ri_phys_footprint,
        cpu: ticks_to_duration(info.ri_user_time + info.ri_system_time),
    })
}

/// Lets a process rest for `settle`, then watches it for `sample`.
pub fn measure_idle(pid: u32, settle: Duration, sample: Duration) -> io::Result<Idle> {
    thread::sleep(settle);
    let start = Instant::now();
    let first = usage(pid)?;
    let mut last = first;
    let mut max_footprint = first.footprint_bytes;
    while start.elapsed() < sample {
        thread::sleep(Duration::from_millis(500).min(sample.saturating_sub(start.elapsed())));
        last = usage(pid)?;
        max_footprint = max_footprint.max(last.footprint_bytes);
    }
    let busy = last.cpu.saturating_sub(first.cpu);
    Ok(Idle {
        max_footprint_mb: max_footprint as f64 / f64::from(1 << 20),
        cpu_percent: 100.0 * busy.as_secs_f64() / start.elapsed().as_secs_f64(),
    })
}

/// The system counts in ticks. On Apple Silicon one tick is about 42 nanoseconds.
pub(crate) fn ticks_to_duration(ticks: u64) -> Duration {
    let mut base = mach_timebase_info_data_t { numer: 0, denom: 0 };
    // SAFETY: fills the struct it is given and cannot fail on supported systems.
    unsafe { mach_timebase_info(&raw mut base) };
    let nanos = u128::from(ticks) * u128::from(base.numer) / u128::from(base.denom);
    Duration::from_nanos(nanos as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;
    use std::process;
    use std::sync::Mutex;
    use std::time::Duration;

    /// Both tests below look at this whole process, so they take turns.
    static ALONE: Mutex<()> = Mutex::new(());

    #[test]
    fn memory_grows_when_memory_is_used() {
        let _alone = ALONE.lock().unwrap();
        let before = usage(process::id()).unwrap().footprint_bytes;
        let block = black_box(vec![1u8; 64 << 20]);
        let after = usage(process::id()).unwrap().footprint_bytes;
        let grown = (after - before) >> 20;
        assert!((60..=80).contains(&grown), "grew by {grown} MB");
        drop(block);
    }

    #[test]
    fn processor_time_is_real_time() {
        let _alone = ALONE.lock().unwrap();
        let clock = own_clock();
        let before = usage(process::id()).unwrap().cpu;
        // Not until some time has passed, because on a busy computer others get a part of it.
        while own_clock() - clock < Duration::from_millis(300) {
            black_box(0);
        }
        let used = usage(process::id()).unwrap().cpu - before;
        assert!(
            (290..=330).contains(&used.as_millis()),
            "used {used:?} instead of 300 ms"
        );
    }

    /// The processor time of this process, as the system's own clock for it says.
    fn own_clock() -> Duration {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: fills the struct it is given.
        let read = unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &raw mut time) };
        assert_eq!(read, 0);
        Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
    }

    #[test]
    fn an_idle_process_uses_almost_nothing() {
        let mut sleeper = process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let idle = measure_idle(sleeper.id(), Duration::ZERO, Duration::from_secs(1));
        sleeper.kill().unwrap();
        sleeper.wait().unwrap();
        let idle = idle.unwrap();
        assert!(idle.cpu_percent < 1.0, "{} %", idle.cpu_percent);
        assert!(
            idle.max_footprint_mb > 0.1 && idle.max_footprint_mb < 20.0,
            "{} MB",
            idle.max_footprint_mb
        );
    }

    #[test]
    fn a_missing_process_is_an_error() {
        assert!(usage(u32::MAX).is_err());
    }
}
