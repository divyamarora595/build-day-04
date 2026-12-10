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

/// Start the command. Returns its PID, or the spawn error.
pub fn start(args: &[String], bias: bool) -> std::io::Result<i32> {
    unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) };
    for sig in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP] {
        handle(sig, forward as *const () as usize, libc::SA_SIGINFO | libc::SA_RESTART);
    }
    // No SA_RESTART: a finished child cuts the sleep short.
    handle(libc::SIGCHLD, wake as *const () as usize, 0);
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..]);
    if bias {
        // Make the kernel pick the command before this tool.
        unsafe {
            cmd.pre_exec(|| {
                let _ = std::fs::write("/proc/self/oom_score_adj", "500");
                Ok(())
            })
        };
    }
    let pid = cmd.spawn()?.id() as i32;
    CHILD.store(pid, Ordering::Relaxed);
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
