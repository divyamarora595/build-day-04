//! Reads /proc/PID/stat and builds the process tree under this process.

use crate::report::{redact, GroupUsage, Point, Usage};
use crate::verdict::{GroupPeak, ProcPeak};
use std::collections::HashMap;
use std::fs;
use std::time::Instant;

const MAX_POINTS: usize = 2000;

struct Stat {
    pid: i32,
    ppid: i32,
    start: u64,
    rss_kb: u64,
    comm: String,
}

struct Seen {
    comm: String,
    cmd: String,
    peak_kb: u64,
}

pub struct Sampler {
    me: i32,
    page_kb: u64,
    seen: HashMap<(i32, u64), Seen>, // a process is its PID and start time
    began: Instant,
    pub timeline: Vec<Point>,
    stride: u64,
    count: u64,
    pub peak_total_mb: u64,
    groups: HashMap<String, (u64, usize)>, // name -> most kb and most members at one moment
}

fn parse_stat(s: &str, page_kb: u64) -> Option<Stat> {
    let (l, r) = (s.find('(')?, s.rfind(')')?);
    let rest: Vec<&str> = s.get(r + 1..)?.split_whitespace().collect();
    Some(Stat {
        pid: s[..l].trim().parse().ok()?,
        comm: s[l + 1..r].to_string(),
        ppid: rest.get(1)?.parse().ok()?,
        start: rest.get(19)?.parse().ok()?,
        rss_kb: rest.get(21)?.parse::<u64>().ok()? * page_kb,
    })
}

fn cmdline(pid: i32) -> Option<String> {
    let raw = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let parts: Vec<_> = raw.split(|&b| b == 0).filter(|a| !a.is_empty()).map(String::from_utf8_lossy).collect();
    (!parts.is_empty()).then(|| redact(&parts.join(" ")))
}

impl Sampler {
    pub fn new() -> Self {
        let page_kb = (unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64) / 1024;
        Sampler {
            me: std::process::id() as i32,
            page_kb,
            seen: HashMap::new(),
            began: Instant::now(),
            timeline: Vec::new(),
            stride: 1,
            count: 0,
            peak_total_mb: 0,
            groups: HashMap::new(),
        }
    }

    /// One scan of /proc: record every descendant of this process.
    /// `stop` is asked before each file is opened. When it says yes the scan is dropped.
    pub fn sample(&mut self, stop: impl Fn() -> bool) {
        let Ok(dir) = fs::read_dir("/proc") else { return };
        let mut all = Vec::new();
        for e in dir.flatten() {
            if !e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if stop() {
                return;
            }
            let text = fs::read_to_string(e.path().join("stat"));
            all.extend(text.ok().and_then(|t| parse_stat(&t, self.page_kb)));
        }
        let mut kids: HashMap<i32, Vec<usize>> = HashMap::new();
        for (i, s) in all.iter().enumerate() {
            kids.entry(s.ppid).or_default().push(i);
        }
        let (mut members, mut stack) = (Vec::new(), vec![self.me]);
        while let Some(p) = stack.pop() {
            for &i in kids.get(&p).into_iter().flatten() {
                members.push(&all[i]);
                stack.push(all[i].pid);
            }
        }
        for s in &members {
            let seen = self.seen.entry((s.pid, s.start)).or_insert_with(|| Seen {
                comm: String::new(),
                cmd: String::new(),
                peak_kb: 0,
            });
            if seen.comm != s.comm {
                // a new process, or one that just ran exec
                seen.comm = s.comm.clone();
                seen.cmd = cmdline(s.pid).unwrap_or_else(|| s.comm.clone());
            }
            seen.peak_kb = seen.peak_kb.max(s.rss_kb);
        }
        let mut now: HashMap<&str, (u64, usize)> = HashMap::new();
        for s in &members {
            let e = now.entry(&s.comm).or_default();
            *e = (e.0 + s.rss_kb, e.1 + 1);
        }
        let big = now.iter().filter(|(_, v)| v.1 >= 3).max_by_key(|(_, v)| v.0);
        let big = big.map(|(name, v)| GroupUsage { name: name.to_string(), mb: v.0 / 1024 });
        for (name, (kb, n)) in now {
            let e = self.groups.entry(name.to_string()).or_default();
            *e = (e.0.max(kb), e.1.max(n));
        }
        let total_mb = members.iter().map(|s| s.rss_kb).sum::<u64>() / 1024;
        self.peak_total_mb = self.peak_total_mb.max(total_mb);
        if self.count.is_multiple_of(self.stride) {
            members.sort_by_key(|s| std::cmp::Reverse(s.rss_kb));
            let top = members.iter().take(3).filter(|s| s.rss_kb > 0);
            let top = top.map(|s| Usage { pid: s.pid, mb: s.rss_kb / 1024 }).collect();
            let t_ms = self.began.elapsed().as_millis() as u64;
            self.timeline.push(Point { t_ms, total_mb, top, group: big });
            if self.timeline.len() > MAX_POINTS {
                let mut keep = false;
                self.timeline.retain(|_| {
                    keep = !keep;
                    keep
                });
                self.stride *= 2;
            }
        }
        self.count += 1;
    }

    pub fn groups(&self) -> Vec<GroupPeak> {
        let g = self.groups.iter();
        g.map(|(name, &(kb, count))| GroupPeak { name: name.clone(), peak_mb: kb / 1024, count }).collect()
    }

    pub fn procs(&self) -> Vec<ProcPeak> {
        let mut v: Vec<_> = self
            .seen
            .iter()
            .map(|(&(pid, _), s)| ProcPeak { pid, name: s.comm.clone(), cmd: s.cmd.clone(), peak_mb: s.peak_kb / 1024 })
            .collect();
        v.sort_by_key(|p| (p.pid, p.peak_mb));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stat_with_spaces_and_parens_in_name() {
        let line = "412 (my (odd) app) S 400 412 400 0 -1 4194304 100 0 0 0 1 2 0 0 20 0 1 0 98765 1000000 300 18446744073709551615";
        let s = parse_stat(line, 4).unwrap();
        assert_eq!((s.pid, s.ppid, s.start, s.rss_kb), (412, 400, 98765, 1200));
        assert_eq!(s.comm, "my (odd) app");
    }
}
