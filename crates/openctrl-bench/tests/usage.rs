//! In a process of their own, because some of them measure this whole process, and other tests would count.
#![cfg(target_os = "macos")]

use openctrl_bench::{measure_idle, usage};
use std::hint::black_box;
use std::process;
use std::sync::Mutex;
use std::time::Duration;

/// Two tests look at this whole process, so they take turns.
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

/// What the system says about this process, on its other clock.
fn processor_time() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: fills the struct it is given.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &raw mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// On Apple Silicon the system counts in ticks. Taken for nanoseconds, the result is 42 times too small.
#[test]
fn processor_time_is_real_time() {
    let _alone = ALONE.lock().unwrap();
    let before = usage(process::id()).unwrap().cpu;
    let start = processor_time();
    // Not by the clock on the wall: on a busy computer this process gets only a part of that time.
    while processor_time() - start < Duration::from_millis(300) {
        black_box(0);
    }
    let used = usage(process::id()).unwrap().cpu - before;
    assert!(
        (290..=400).contains(&used.as_millis()),
        "used {used:?} in 300 ms"
    );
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
