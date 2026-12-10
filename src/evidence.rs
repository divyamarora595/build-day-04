//! Reads the kernel kill counter, the memory limit and the kernel peak.

use crate::verdict::Counter;
use std::fs;
use std::path::{Path, PathBuf};

struct Cgroup {
    counter: PathBuf,
    limit: PathBuf,
    usage: PathBuf,
}

pub struct Evidence {
    cg: Option<Cgroup>,
    before: Option<(&'static str, u64)>,
    mem_total_kb: u64,
}

/// Find the memory cgroup of a process, on cgroup v2 or v1.
fn find_cgroup(pid: i32) -> Option<Cgroup> {
    let text = fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    for line in text.lines() {
        let mut parts = line.splitn(3, ':');
        let (_, ctl, path) = (parts.next()?, parts.next()?, parts.next()?);
        let (root, names) = if ctl.is_empty() {
            ("/sys/fs/cgroup", ["memory.events", "memory.max", "memory.current"])
        } else if ctl.split(',').any(|c| c == "memory") {
            ("/sys/fs/cgroup/memory", ["memory.oom_control", "memory.limit_in_bytes", "memory.usage_in_bytes"])
        } else {
            continue;
        };
        let nested = Path::new(root).join(path.trim_start_matches('/'));
        for dir in [nested, PathBuf::from(root)] {
            if dir.join(names[0]).exists() {
                return Some(Cgroup {
                    counter: dir.join(names[0]),
                    limit: dir.join(names[1]),
                    usage: dir.join(names[2]),
                });
            }
        }
    }
    None
}

fn oom_kill(path: &Path) -> Option<u64> {
    let text = fs::read_to_string(path).ok()?;
    text.lines().find_map(|l| l.strip_prefix("oom_kill ")?.trim().parse().ok())
}

fn read_u64(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn meminfo(key: &str) -> Option<u64> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':')?.split_whitespace().next()?.parse().ok())
}

/// Largest peak of any finished child, in MB (ru_maxrss is in KB).
pub fn kernel_peak_mb() -> u64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_CHILDREN, &mut ru) };
    ru.ru_maxrss.max(0) as u64 / 1024
}

impl Evidence {
    /// Call right after the command starts, to read the counter before.
    pub fn start(child_pid: i32) -> Self {
        let cg = find_cgroup(child_pid).or_else(|| find_cgroup(std::process::id() as i32));
        let mut e = Evidence { cg, before: None, mem_total_kb: meminfo("MemTotal").unwrap_or(0) };
        e.before = e.counter();
        e
    }

    /// Cgroup counter first, then the machine counter in /proc/vmstat.
    fn counter(&self) -> Option<(&'static str, u64)> {
        if let Some(n) = self.cg.as_ref().and_then(|c| oom_kill(&c.counter)) {
            return Some(("cgroup", n));
        }
        let text = fs::read_to_string("/proc/vmstat").ok()?;
        let n = text.lines().find_map(|l| l.strip_prefix("oom_kill ")?.trim().parse().ok())?;
        Some(("system", n))
    }

    pub fn finish(&self) -> Option<Counter> {
        let (scope, after) = self.counter()?;
        let (bscope, before) = self.before?;
        (scope == bscope).then(|| Counter { scope, delta: after.saturating_sub(before) })
    }

    fn limit_bytes(&self) -> Option<u64> {
        let l = read_u64(&self.cg.as_ref()?.limit)?; // "max" does not parse
        (l < self.mem_total_kb * 1024).then_some(l)
    }

    pub fn limit_mb(&self) -> Option<u64> {
        self.limit_bytes().map(|b| b >> 20)
    }

    pub fn mem_total_mb(&self) -> u64 {
        self.mem_total_kb / 1024
    }

    /// Free share of the limit, or of the machine when there is no limit.
    pub fn free_fraction(&self) -> f64 {
        if let (Some(limit), Some(cg)) = (self.limit_bytes(), &self.cg) {
            if let Some(used) = read_u64(&cg.usage) {
                return limit.saturating_sub(used) as f64 / limit as f64;
            }
        }
        match (meminfo("MemAvailable"), self.mem_total_kb) {
            (Some(a), t) if t > 0 => a as f64 / t as f64,
            _ => 1.0,
        }
    }
}
