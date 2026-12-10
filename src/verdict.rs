//! Pure function: samples and evidence in, answer out.

use crate::report::{Culprit, Verdict};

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

/// Largest memory a set of same-named processes held at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupPeak {
    pub name: String,
    pub peak_mb: u64,
    pub count: usize,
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
    pub groups: &'a [GroupPeak],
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
        // The command ended by itself, but the kernel killed something while its tree
        // was close to the limit. Only the cgroup counter is narrow enough to say this.
        Some(c) if !killed && i.signal.is_none() && c.scope == "cgroup" && c.delta > 0 && near_limit(i) => (
            Verdict::Child,
            format!("cgroup oom_kill rose by {}, and this command's memory reached {} of {} MB", c.delta, i.sampled_total_peak_mb, i.limit_mb.unwrap_or(0)),
        ),
        _ if !killed => (Verdict::Ok, "the command was not killed by SIGKILL".to_string()),
        // The counter covers the whole cgroup or machine. If this command never came
        // near the limit, another process was probably the one killed.
        Some(c) if c.delta > 0 && !plausible(i, c) => (
            Verdict::Unknown,
            format!("{} oom_kill rose by {}, but this command's memory peaked at {} MB, far from the limit", c.scope, c.delta, i.kernel_peak_mb.max(i.sampled_total_peak_mb)),
        ),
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
    if !matches!(verdict, Verdict::Memory | Verdict::Likely | Verdict::Child) {
        return Answer { verdict, proof, culprit: None };
    }
    let culprit = name_culprit(i.procs, i.groups, i.sampled_total_peak_mb, i.kernel_peak_mb);
    let mut proof = proof;
    if culprit.is_none() && i.kernel_peak_mb > 0 {
        proof += &format!("; a process reached {} MB between samples", i.kernel_peak_mb);
    }
    Answer { verdict, proof, culprit }
}

/// The answer when the sampling process was killed and there are no samples.
/// One kill in the counter is taken to be the sampler's own, so it proves nothing.
pub fn without_samples(killed: bool, signalled: bool, counter: Option<Counter>, limit_mb: Option<u64>) -> (Verdict, String) {
    let rose = counter.filter(|c| c.scope == "cgroup" && c.delta > 1).map(|c| c.delta);
    let proof = |n| format!("cgroup oom_kill rose by {n}, and the sampling process was one of the killed");
    match rose {
        Some(n) if killed => (Verdict::Memory, proof(n)),
        Some(n) if !signalled && limit_mb.is_some() => (Verdict::Child, proof(n)),
        _ if killed => (Verdict::Unknown, "the sampling process was killed, and the counter does not show that memory killed the command".to_string()),
        _ => (Verdict::Ok, "the sampling process was killed, so this run was not fully watched".to_string()),
    }
}

/// Did the whole tree reach 80 percent of the limit?
fn near_limit(i: &Input) -> bool {
    i.limit_mb.is_some_and(|l| i.sampled_total_peak_mb * 5 >= l * 4)
}

/// Did this command use enough memory to be the one the kernel killed?
fn plausible(i: &Input, c: &Counter) -> bool {
    let peak = i.kernel_peak_mb.max(i.sampled_total_peak_mb);
    match (c.scope, i.limit_mb) {
        ("cgroup", Some(limit)) => peak * 2 >= limit,
        ("cgroup", None) => true,
        _ => peak * 20 >= i.mem_total_mb,
    }
}

/// Name a process only when its sampled peak is at least 80 percent of the
/// kernel peak. Name a group when many processes with one name hold most of
/// the memory together.
fn name_culprit(procs: &[ProcPeak], groups: &[GroupPeak], total_peak_mb: u64, kernel_peak_mb: u64) -> Option<Culprit> {
    let top = procs.iter().max_by_key(|p| p.peak_mb)?;
    let reference = if kernel_peak_mb > 0 { kernel_peak_mb } else { top.peak_mb };
    if top.peak_mb * 5 < reference * 4 || total_peak_mb == 0 {
        return None; // the biggest process was not seen at its real size
    }
    // Shares are of the most memory the whole tree held at one moment.
    if top.peak_mb * 10 >= total_peak_mb * 6 {
        return Some(Culprit { pid: top.pid, cmd: top.cmd.clone(), peak_mb: top.peak_mb, group: None });
    }
    let g = groups.iter().filter(|g| g.count >= 3).max_by_key(|g| g.peak_mb)?;
    if g.peak_mb * 10 < total_peak_mb * 6 {
        return None;
    }
    let big = procs.iter().filter(|p| p.name == g.name).max_by_key(|p| p.peak_mb)?;
    Some(Culprit { pid: big.pid, cmd: format!("{} x{}", g.name, g.count), peak_mb: g.peak_mb, group: Some(g.name.clone()) })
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
    #[test]
    fn without_samples_one_kill_proves_nothing() {
        assert_eq!(without_samples(true, true, rose(1), Some(200)).0, Verdict::Unknown);
        assert_eq!(without_samples(true, true, rose(2), Some(200)).0, Verdict::Memory);
        assert_eq!(without_samples(false, false, rose(2), Some(200)).0, Verdict::Child);
        assert_eq!(without_samples(false, false, rose(1), Some(200)).0, Verdict::Ok);
        assert_eq!(without_samples(false, false, rose(2), None).0, Verdict::Ok);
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
            groups: &[],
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
        let groups = [GroupPeak { name: "worker".into(), peak_mb: 200, count: 8 }];
        let mut i = input(&procs);
        i.kernel_peak_mb = 25;
        i.groups = &groups;
        let c = decide(&i).culprit.unwrap();
        assert_eq!(c.cmd, "worker x8");
        assert_eq!(c.peak_mb, 200);
        assert_eq!(c.group.as_deref(), Some("worker"));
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
    fn a_killed_child_is_reported_when_the_command_survives() {
        let procs = [p(1, "make", 2), p(2, "cc1", 139)];
        for code in [0, 2] {
            let mut i = input(&procs);
            i.exit_code = code;
            i.signal = None;
            let a = decide(&i);
            assert_eq!(a.verdict, Verdict::Child);
            assert_eq!(a.culprit.unwrap().pid, 2);
        }
    }

    // Another program in the same cgroup was killed while this small command ran.
    #[test]
    fn other_exits_are_ok_when_the_command_stayed_small() {
        let procs = [p(1, "a", 20)];
        for (code, sig) in [(0, None), (1, None), (143, Some(15))] {
            let mut i = input(&procs);
            i.exit_code = code;
            i.signal = sig;
            i.sampled_total_peak_mb = 20;
            let a = decide(&i);
            assert_eq!(a.verdict, Verdict::Ok);
            assert!(a.culprit.is_none());
        }
    }

    // Review finding: 30 short-lived workers, one after another, are not a group.
    #[test]
    fn workers_that_never_overlapped_are_not_a_group() {
        let mut procs: Vec<ProcPeak> = (0..30).map(|n| p(100 + n, "worker", 12)).collect();
        procs.push(p(500, "grower", 150));
        let groups = [GroupPeak { name: "worker".into(), peak_mb: 12, count: 1 }];
        let mut i = input(&procs);
        i.kernel_peak_mb = 300;
        i.groups = &groups;
        assert!(decide(&i).culprit.is_none());
    }

    // Review finding: an unrelated process was killed in the same cgroup.
    #[test]
    fn counter_rise_with_tiny_peak_is_not_blamed_on_the_command() {
        let procs = [p(1, "sh", 1)];
        let mut i = input(&procs);
        i.kernel_peak_mb = 1;
        i.sampled_total_peak_mb = 1;
        let a = decide(&i);
        assert_eq!(a.verdict, Verdict::Unknown);
        assert!(a.culprit.is_none());
    }
}
