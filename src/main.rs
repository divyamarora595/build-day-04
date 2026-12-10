mod evidence;
mod keeper;
mod report;
mod runner;
mod sampler;
mod verdict;

use report::{redact, Report};
use std::sync::atomic::Ordering;
use std::time::Duration;

const USAGE: &str = "usage: whykilled [--no-bias] [--] <command> [args...]";
const HELP: &str = "whykilled: run a command and say whether low memory killed it

usage: whykilled [--no-bias] [--] <command> [args...]

  --no-bias    do not raise the command's oom_score_adj by 500
  -V, --version
  -h, --help

Exit code, stdout and stdin are those of the command. Messages go to stderr.
Each run writes whykilled-report.json and whykilled-report.html to the current directory.";

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut bias = true;
    while let Some(a) = args.first() {
        match a.as_str() {
            "--no-bias" => bias = false,
            "--" => {
                args.remove(0);
                break;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return;
            }
            "-V" | "--version" => {
                println!("whykilled {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            _ => break,
        }
        args.remove(0);
    }
    if args.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }

    // Signals are caught before the fork, so neither process dies of Ctrl-C early.
    runner::catch_signals();
    let score = runner::own_score();
    let shared = keeper::split(&args);
    if bias {
        // When only this tool is left, the kernel should take the sampler, not the keeper.
        runner::set_score(runner::sampler_score(score));
    }

    let pid = match runner::start(&args, bias.then_some(score), &shared.command_pid) {
        Ok(pid) => pid,
        Err(e) => {
            let (msg, code) = match e.kind() {
                std::io::ErrorKind::NotFound => ("command not found".to_string(), 127),
                std::io::ErrorKind::PermissionDenied => ("permission denied".to_string(), 126),
                _ => (e.to_string(), 126),
            };
            eprintln!("whykilled: {}: {msg}", args[0]);
            std::process::exit(code);
        }
    };
    let ev = evidence::Evidence::start(pid);
    let mut sampler = sampler::Sampler::new();
    let mut sample_ms = 50;
    let mut paused = 0;
    let exit = runner::wait(pid, || {
        // Sampling opens files. Right after a kill that can make the kernel kill
        // again and pick this tool, so wait, but not for more than 100 ms.
        if paused < 50 && ev.is_full_after_a_kill() {
            paused += 1;
            return Duration::from_millis(2);
        }
        paused = 0;
        sampler.sample(|| ev.is_full_after_a_kill());
        // Sample faster when free memory in the limit drops under 25 percent.
        let ms = if ev.free_fraction() < 0.25 { 10 } else { 50 };
        sample_ms = sample_ms.min(ms);
        Duration::from_millis(ms)
    });
    shared.ended.store(keeper::pack(exit.code, exit.signal), Ordering::SeqCst);

    let kernel_peak_mb = evidence::kernel_peak_mb();
    let limit_mb = ev.limit_mb();
    let answer = verdict::decide(&verdict::Input {
        exit_code: exit.code,
        signal: exit.signal,
        counter: ev.finish(),
        kernel_peak_mb,
        sampled_total_peak_mb: sampler.peak_total_mb,
        limit_mb,
        mem_total_mb: ev.mem_total_mb(),
        procs: &sampler.procs(),
        groups: &sampler.groups(),
    });
    let rep = Report {
        command: redact(&args.join(" ")),
        exit_code: exit.code,
        signal: exit.signal,
        verdict: answer.verdict,
        proof: answer.proof,
        culprit: answer.culprit,
        kernel_peak_mb,
        limit_mb,
        sample_ms,
        timeline: sampler.timeline,
        sampler_killed: false,
    };
    for line in report::summary(&rep) {
        eprintln!("{line}");
    }
    if let Err(e) = report::write_files(&rep) {
        eprintln!("whykilled: cannot write the report: {e}");
    }
    shared.reported.store(1, Ordering::SeqCst);
    runner::finish(exit.code, exit.signal);
}
