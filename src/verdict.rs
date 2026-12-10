//! Pure function: samples and evidence in, answer out.

use crate::report::{Culprit, Verdict};
use std::collections::HashMap;

/// The change of the kernel kill counter during the run.
#[derive(Debug, Clone, PartialEq)]
pub struct Counter {
    /// "cgroup" or "system"
    pub scope: &'static str,
    pub delta: u64,
}

/// Peak of one sampled process.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcPeak {
    pub pid: i32,
    pub name: String,
    pub cmd: String,
    pub peak_mb: u64,
}

pub struct Input<'a> {
    pub exit_code: i32,
    pub signal: Option<i32>,
    pub counter: Option<Counter>,
    pub kernel_peak_mb: u64,
    pub sampled_total_peak_mb: u64,
    pub limit_mb: Option<u64>,
    pub mem_total_mb: u64,
    pub procs: &'a [ProcPeak],
}

#[derive(Debug, PartialEq)]
pub struct Answer {
    pub verdict: Verdict,
    pub proof: String,
    pub culprit: Option<Culprit>,
}

pub fn decide(i: &Input) -> Answer {
    let killed = i.signal == Some(9) || i.exit_code == 137;
    let (verdict, proof) = match &i.counter {
        _ if !killed => (Verdict::Ok, "the command was not killed by SIGKILL".to_string()),
        Some(c) if c.delta > 0 => (Verdict::Memory, format!("{} oom_kill rose by {}", c.scope, c.delta)),
        Some(c) => (Verdict::Unknown, format!("killed, but the {} oom_kill counter did not rise", c.scope)),
        None => {
            let cap = i.limit_mb.unwrap_or(i.mem_total_mb);
            let peak = i.kernel_peak_mb.max(i.sampled_total_peak_mb);
            if cap > 0 && peak * 10 >= cap * 9 {
                (Verdict::Likely, format!("no kill counter readable; memory reached {peak} of {cap} MB"))
            } else {
                (Verdict::Unknown, "killed, no kill counter readable and memory was not near the limit".to_string())
            }
        }
    };
    if !matches!(verdict, Verdict::Memory | Verdict::Likely) {
        return Answer { verdict, proof, culprit: None };
    }
    let culprit = name_culprit(i.procs, i.kernel_peak_mb);
    let mut proof = proof;
    if culprit.is_none() && i.kernel_peak_mb > 0 {
        proof += &format!("; a process reached {} MB between samples", i.kernel_peak_mb);
    }
    Answer { verdict, proof, culprit }
}

/// Name a process only when its sampled peak is at least 80 percent of the
/// kernel peak. Name a group when many processes with one name hold most of
/// the memory together.
fn name_culprit(procs: &[ProcPeak], kernel_peak_mb: u64) -> Option<Culprit> {
    let top = procs.iter().max_by_key(|p| p.peak_mb)?;
    let total: u64 = procs.iter().map(|p| p.peak_mb).sum();
    let reference = if kernel_peak_mb > 0 { kernel_peak_mb } else { top.peak_mb };
    if top.peak_mb * 5 < reference * 4 || total == 0 {
        return None; // the biggest process was not seen at its real size
    }
    if top.peak_mb * 10 >= total * 6 {
        return Some(Culprit { pid: top.pid, cmd: top.cmd.clone(), peak_mb: top.peak_mb });
    }
    let mut groups: HashMap<&str, Vec<&ProcPeak>> = HashMap::new();
    for p in procs {
        groups.entry(&p.name).or_default().push(p);
    }
    let (name, members) = groups.into_iter().max_by_key(|(_, m)| m.iter().map(|p| p.peak_mb).sum::<u64>())?;
    let sum: u64 = members.iter().map(|p| p.peak_mb).sum();
    if members.len() < 3 || sum * 10 < total * 6 {
        return None;
    }
    let big = members.iter().max_by_key(|p| p.peak_mb)?;
    Some(Culprit { pid: big.pid, cmd: format!("{name} x{}", members.len()), peak_mb: sum })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: i32, name: &str, mb: u64) -> ProcPeak {
        ProcPeak { pid, name: name.into(), cmd: format!("{name} --run"), peak_mb: mb }
    }
    fn rose(n: u64) -> Option<Counter> {
        Some(Counter { scope: "cgroup", delta: n })
    }
    fn input(procs: &[ProcPeak]) -> Input<'_> {
        Input {
            exit_code: 137,
            signal: Some(9),
            counter: rose(1),
            kernel_peak_mb: 140,
            sampled_total_peak_mb: 200,
            limit_mb: Some(200),
            mem_total_mb: 8000,
            procs,
        }
    }

    // Recorded: a holder with 60 MB and a grower that reached 140 MB, 10 ms samples.
    #[test]
    fn names_the_grower_not_the_holder() {
        let procs = [p(10, "holder", 60), p(11, "grower", 139)];
        let a = decide(&input(&procs));
        assert_eq!(a.verdict, Verdict::Memory);
        assert_eq!(a.proof, "cgroup oom_kill rose by 1");
        assert_eq!(a.culprit.unwrap().pid, 11);
    }

    // Recorded: 200 ms samples saw only 61 MB while the kernel saw 140 MB.
    #[test]
    fn does_not_blame_when_the_grower_was_missed() {
        let procs = [p(10, "holder", 60), p(11, "grower", 61)];
        let a = decide(&input(&procs));
        assert_eq!(a.verdict, Verdict::Memory);
        assert!(a.culprit.is_none());
        assert!(a.proof.contains("a process reached 140 MB between samples"));
    }

    #[test]
    fn names_a_group_of_eight() {
        let mut procs: Vec<ProcPeak> = (0..8).map(|n| p(100 + n, "worker", 25)).collect();
        procs.push(p(1, "sh", 1));
        let mut i = input(&procs);
        i.kernel_peak_mb = 25;
        let c = decide(&i).culprit.unwrap();
        assert_eq!(c.cmd, "worker x8");
        assert_eq!(c.peak_mb, 200);
    }

    #[test]
    fn two_equal_processes_are_not_a_group() {
        let procs = [p(1, "a", 100), p(2, "a", 100)];
        let mut i = input(&procs);
        i.kernel_peak_mb = 100;
        assert!(decide(&i).culprit.is_none());
    }

    #[test]
    fn many_small_names_give_no_culprit() {
        let procs = [p(1, "a", 50), p(2, "b", 50), p(3, "c", 50)];
        let mut i = input(&procs);
        i.kernel_peak_mb = 50;
        assert!(decide(&i).culprit.is_none());
    }

    #[test]
    fn sigkill_without_counter_rise_is_unknown() {
        let procs = [p(1, "a", 10)];
        let mut i = input(&procs);
        i.counter = Some(Counter { scope: "cgroup", delta: 0 });
        let a = decide(&i);
        assert_eq!(a.verdict, Verdict::Unknown);
        assert!(a.culprit.is_none());
    }

    #[test]
    fn no_counter_near_limit_is_likely() {
        let procs = [p(1, "a", 190)];
        let mut i = input(&procs);
        i.counter = None;
        i.kernel_peak_mb = 190;
        let a = decide(&i);
        assert_eq!(a.verdict, Verdict::Likely);
        assert_eq!(a.culprit.unwrap().pid, 1);
    }

    #[test]
    fn no_counter_far_from_limit_is_unknown() {
        let procs = [p(1, "a", 20)];
        let mut i = input(&procs);
        i.counter = None;
        i.kernel_peak_mb = 20;
        i.sampled_total_peak_mb = 20;
        assert_eq!(decide(&i).verdict, Verdict::Unknown);
    }

    #[test]
    fn exit_137_by_itself_counts_as_killed_shape() {
        let procs = [p(1, "a", 20)];
        let mut i = input(&procs);
        i.signal = None;
        i.counter = Some(Counter { scope: "system", delta: 0 });
        assert_eq!(decide(&i).verdict, Verdict::Unknown);
    }

    #[test]
    fn other_exits_are_ok_even_if_counter_rose() {
        let procs = [p(1, "a", 20)];
        for (code, sig) in [(0, None), (1, None), (143, Some(15))] {
            let mut i = input(&procs);
            i.exit_code = code;
            i.signal = sig;
            let a = decide(&i);
            assert_eq!(a.verdict, Verdict::Ok);
            assert!(a.culprit.is_none());
        }
    }
}
