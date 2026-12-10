//! Starts the command, passes signals, keeps the exit code.

use libc::{c_int, c_void, siginfo_t};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

static CHILD: AtomicI32 = AtomicI32::new(0);

pub struct Exit {
    pub code: i32,
    pub signal: Option<i32>,
}

/// Pass a signal on to the command, unless the terminal already sent it to
/// the whole process group (Ctrl-C), which would deliver it twice.
extern "C" fn forward(sig: c_int, info: *mut siginfo_t, _: *mut c_void) {
    let pid = CHILD.load(Ordering::Relaxed);
    if pid > 0 && unsafe { (*info).si_code } != libc::SI_KERNEL {
        unsafe { libc::kill(pid, sig) };
    }
}

extern "C" fn wake(_: c_int) {}

fn handle(sig: c_int, handler: usize, flags: c_int) {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handler;
        sa.sa_flags = flags;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(sig, &sa, std::ptr::null_mut());
    }
}

/// The command's oom_score_adj. It must be above our own score, which is
/// already 500 inside some CI runners, GitHub Actions among them.
fn biased_score(own: i32) -> i32 {
    (own + 500).min(1000)
}

/// The sampling process scores a little above the keeper, which started with `own`.
pub fn sampler_score(own: i32) -> i32 {
    (own + 100).min(1000)
}

pub fn own_score() -> i32 {
    let own = std::fs::read_to_string("/proc/self/oom_score_adj").unwrap_or_default();
    own.trim().parse().unwrap_or(0)
}

pub fn set_score(score: i32) {
    let _ = std::fs::write("/proc/self/oom_score_adj", score.to_string());
}

/// Pass SIGINT, SIGQUIT, SIGTERM and SIGHUP on instead of dying of them.
pub fn catch_signals() {
    for sig in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP] {
        handle(sig, forward as *const () as usize, libc::SA_SIGINFO | libc::SA_RESTART);
    }
}

/// Where caught signals go.
pub fn forward_to(pid: i32) {
    CHILD.store(pid, Ordering::Relaxed);
}

/// Exit like the command did. Dies of the same signal, so a shell script around
/// us stops on Ctrl-C like it would with the command alone.
pub fn finish(code: i32, signal: Option<i32>) -> ! {
    if let Some(sig @ (libc::SIGINT | libc::SIGTERM | libc::SIGHUP | libc::SIGPIPE)) = signal {
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::kill(std::process::id() as i32, sig);
        }
    }
    std::process::exit(code)
}

/// Start the command. Returns its PID, or the spawn error. `bias` is the keeper's
/// own score. The command writes its PID to `started` before it runs.
pub fn start(args: &[String], bias: Option<i32>, started: &'static AtomicI32) -> std::io::Result<i32> {
    unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) };
    // No SA_RESTART: a finished child cuts the sleep short.
    handle(libc::SIGCHLD, wake as *const () as usize, 0);
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..]);
    // Make the kernel pick the command before this tool.
    let score = bias.map(|own| biased_score(own).to_string());
    unsafe {
        cmd.pre_exec(move || {
            if let Some(score) = &score {
                let _ = std::fs::write("/proc/self/oom_score_adj", score);
            }
            started.store(libc::getpid(), Ordering::SeqCst);
            Ok(())
        })
    };
    let pid = cmd.spawn()?.id() as i32;
    forward_to(pid);
    Ok(pid)
}

fn sleep(d: Duration) {
    let ts = libc::timespec { tv_sec: d.as_secs() as _, tv_nsec: d.subsec_nanos() as _ };
    unsafe { libc::nanosleep(&ts, std::ptr::null_mut()) };
}

/// Wait for the command. `tick` runs once per round and returns the pause.
/// Orphans that became our children are reaped on the way.
pub fn wait(pid: i32, mut tick: impl FnMut() -> Duration) -> Exit {
    loop {
        let pause = tick();
        loop {
            let mut st = 0;
            let r = unsafe { libc::waitpid(-1, &mut st, libc::WNOHANG) };
            if r == pid {
                return if libc::WIFSIGNALED(st) {
                    let s = libc::WTERMSIG(st);
                    Exit { code: 128 + s, signal: Some(s) }
                } else {
                    Exit { code: libc::WEXITSTATUS(st), signal: None }
                };
            }
            if r > 0 || (r < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR)) {
                continue;
            }
            if r < 0 {
                return Exit { code: 1, signal: None }; // no child left to wait for
            }
            break;
        }
        sleep(pause);
    }
}

#[cfg(test)]
mod tests {
    use super::{biased_score, sampler_score};

    #[test]
    fn the_command_scores_above_this_tool() {
        assert_eq!(biased_score(0), 500);
        assert_eq!(biased_score(500), 1000);
        assert_eq!(biased_score(900), 1000);
        assert_eq!(biased_score(-500), 0);
        // command above sampler, sampler above keeper
        for own in [0, 500] {
            assert!(biased_score(own) > sampler_score(own) && sampler_score(own) > own);
        }
    }
}
