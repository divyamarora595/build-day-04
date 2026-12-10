//! Reads the kernel kill counter, the memory limit and the kernel peak.

use crate::verdict::Counter;
use std::fs;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

struct Cgroup {
    counter: PathBuf,
    limit: PathBuf,
    usage: PathBuf,
    stat: PathBuf,
}

pub struct Evidence {
    cg: Option<Cgroup>,
    before: Option<(&'static str, u64)>,
    mem_total_kb: u64,
    // Held open. Reading them again needs no new kernel memory, opening them does.
    usage: Option<fs::File>,
    stat: Option<fs::File>,
    kills: Option<fs::File>,
    limit: Option<u64>,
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
                    stat: dir.join("memory.stat"),
                });
            }
        }
    }
    None
}

fn oom_kill_line(text: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix("oom_kill ")?.trim().parse().ok())
}

fn oom_kill(path: &Path) -> Option<u64> {
    oom_kill_line(&fs::read_to_string(path).ok()?)
}

fn read_u64(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn read_held<'a>(file: &fs::File, buf: &'a mut [u8]) -> Option<&'a str> {
    let n = file.read_at(buf, 0).ok()?;
    std::str::from_utf8(&buf[..n]).ok()
}

/// File cache in a memory.stat text, in bytes. The kernel can drop it.
fn file_cache(stat: &str) -> u64 {
    let hier = stat.contains("total_inactive_file "); // cgroup v1
    let keys = if hier { ["total_inactive_file ", "total_active_file "] } else { ["inactive_file ", "active_file "] };
    stat.lines().filter_map(|l| keys.iter().find_map(|k| l.strip_prefix(k)?.parse::<u64>().ok())).sum()
}

/// True when the memory that cannot be dropped is within 1/32 of the limit, at most 16 MB.
fn at_limit(limit: u64, used: u64, cache: u64) -> bool {
    limit.saturating_sub(used.saturating_sub(cache)) < (limit / 32).min(16 << 20)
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
        let mem_total_kb = meminfo("MemTotal").unwrap_or(0);
        let open = |f: fn(&Cgroup) -> &PathBuf| cg.as_ref().and_then(|c| fs::File::open(f(c)).ok());
        let (usage, stat, kills) = (open(|c| &c.usage), open(|c| &c.stat), open(|c| &c.counter));
        let limit = cg.as_ref().and_then(|c| read_u64(&c.limit)); // "max" does not parse
        let limit = limit.filter(|&l| l < mem_total_kb * 1024);
        let mut e = Evidence { cg, before: None, mem_total_kb, usage, stat, kills, limit };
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

    pub fn limit_mb(&self) -> Option<u64> {
        self.limit.map(|b| b >> 20)
    }

    fn used_bytes(&self) -> Option<u64> {
        read_held(self.usage.as_ref()?, &mut [0; 32])?.trim().parse().ok()
    }

    /// The kernel killed something here and the limit is still full, because the
    /// memory is not released yet. A new allocation now can make it kill again.
    pub fn is_full_after_a_kill(&self) -> bool {
        let (Some(kills), Some(("cgroup", before))) = (&self.kills, self.before) else {
            return false;
        };
        let mut buf = [0; 512];
        let now = read_held(kills, &mut buf).and_then(oom_kill_line);
        now.is_some_and(|n| n > before) && self.is_full()
    }

    fn is_full(&self) -> bool {
        let (Some(limit), Some(used), Some(stat)) = (self.limit, self.used_bytes(), &self.stat) else {
            return false;
        };
        let mut buf = [0; 8192];
        at_limit(limit, used, read_held(stat, &mut buf).map_or(0, file_cache))
    }

    pub fn mem_total_mb(&self) -> u64 {
        self.mem_total_kb / 1024
    }

    /// Free share of the limit, or of the machine when there is no limit.
    pub fn free_fraction(&self) -> f64 {
        if let (Some(limit), Some(used)) = (self.limit, self.used_bytes()) {
            return limit.saturating_sub(used) as f64 / limit as f64;
        }
        match (meminfo("MemAvailable"), self.mem_total_kb) {
            (Some(a), t) if t > 0 => a as f64 / t as f64,
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{at_limit, file_cache};

    #[test]
    fn a_limit_full_of_file_cache_is_not_full() {
        let mb = 1 << 20;
        assert!(at_limit(200 * mb, 198 * mb, 0));
        assert!(!at_limit(200 * mb, 150 * mb, 0));
        assert!(!at_limit(200 * mb, 200 * mb, 80 * mb));
    }

    #[test]
    fn file_cache_is_read_from_both_cgroup_versions() {
        assert_eq!(file_cache("anon 5\ninactive_file 10\nactive_file 20\n"), 30);
        assert_eq!(file_cache("inactive_file 1\ntotal_inactive_file 10\ntotal_active_file 20\n"), 30);
    }
}
