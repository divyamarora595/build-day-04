//! Splits whykilled in two. The sampling process does the work. The keeper only
//! waits, so the kernel has no reason to pick it. If the sampling process is
//! killed, the keeper still returns the command's result and writes a short report.

use crate::report::{self, redact, Report};
use crate::{evidence, runner, verdict};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

/// What the sampling process tells the keeper. Lives in memory both can see.
#[derive(Default)]
pub struct Shared {
    pub command_pid: AtomicI32,
    /// 0 while the command runs, then packed by `pack`.
    pub ended: AtomicI32,
    /// 1 once the full report is on disk.
    pub reported: AtomicI32,
}

pub fn pack(code: i32, signal: Option<i32>) -> i32 {
    1 + code + 1000 * signal.unwrap_or(0)
}

fn unpack(v: i32) -> (i32, Option<i32>) {
    let v = v - 1;
    (v % 1000, (v >= 1000).then_some(v / 1000))
}

/// A zeroed `Shared` that stays shared across fork.
fn shared() -> Option<&'static Shared> {
    let len = std::mem::size_of::<Shared>();
    let flags = libc::MAP_SHARED | libc::MAP_ANONYMOUS;
    let p = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, flags, -1, 0) };
    // Zeroed memory is a valid Shared: three atomics at 0.
    (p != libc::MAP_FAILED).then(|| unsafe { &*(p as *const Shared) })
}

/// Fork. Returns in the sampling process. The keeper never returns.
/// Without a fork there is no keeper, and the caller does the work alone.
pub fn split(command: &[String]) -> &'static Shared {
    let Some(sh) = shared() else { return Box::leak(Box::default()) };
    // If the sampling process dies, its children become ours.
    unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) };
    let ev = evidence::Evidence::start(std::process::id() as i32);
    match unsafe { libc::fork() } {
        p if p <= 0 => sh,
        sampler => guard(sampler, sh, &ev, command),
    }
}

fn wait_for(pid: i32) -> Option<(i32, Option<i32>)> {
    loop {
        let mut st = 0;
        let r = unsafe { libc::waitpid(-1, &mut st, 0) };
        if r == pid {
            return Some(if libc::WIFSIGNALED(st) {
                (128 + libc::WTERMSIG(st), Some(libc::WTERMSIG(st)))
            } else {
                (libc::WEXITSTATUS(st), None)
            });
        }
        if r < 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return None; // no child left
        }
    }
}

fn guard(sampler: i32, sh: &Shared, ev: &evidence::Evidence, command: &[String]) -> ! {
    runner::forward_to(sampler);
    let (code, signal) = wait_for(sampler).unwrap_or((1, None));
    if signal != Some(libc::SIGKILL) {
        runner::finish(code, signal);
    }
    let pid = sh.command_pid.load(Ordering::SeqCst);
    if pid == 0 {
        eprintln!("whykilled: killed before the command started");
        std::process::exit(137);
    }
    runner::forward_to(pid);
    let ended = match sh.ended.load(Ordering::SeqCst) {
        0 => wait_for(pid).unwrap_or((137, Some(libc::SIGKILL))),
        v => unpack(v),
    };
    if sh.reported.load(Ordering::SeqCst) == 0 {
        write_short_report(ev, command, ended);
    }
    runner::finish(ended.0, ended.1)
}

fn write_short_report(ev: &evidence::Evidence, command: &[String], (code, signal): (i32, Option<i32>)) {
    // Memory of killed processes can stay counted for a moment. Allocate after that.
    std::thread::sleep(Duration::from_millis(100));
    let limit_mb = ev.limit_mb();
    let killed = signal == Some(libc::SIGKILL) || code == 137;
    let (verdict, proof) = verdict::without_samples(killed, signal.is_some(), ev.finish(), limit_mb);
    let rep = Report {
        command: redact(&command.join(" ")),
        exit_code: code,
        signal,
        verdict,
        proof,
        culprit: None,
        kernel_peak_mb: evidence::kernel_peak_mb(),
        limit_mb,
        sample_ms: 0,
        timeline: Vec::new(),
        sampler_killed: true,
    };
    eprintln!("whykilled: the sampling process was killed, so the report is short");
    for line in report::summary(&rep) {
        eprintln!("{line}");
    }
    if let Err(e) = report::write_files(&rep) {
        eprintln!("whykilled: cannot write the report: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_result_survives_packing() {
        for (code, signal) in [(0, None), (3, None), (137, None), (137, Some(9)), (143, Some(15))] {
            assert_eq!(unpack(pack(code, signal)), (code, signal));
        }
    }
}
