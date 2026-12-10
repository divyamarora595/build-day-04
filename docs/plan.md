# Whykilled execution plan

Day 4. Repo `divyamarora595/build-day-04`. Written Dec 10 2026.

## Goal

Run `whykilled <command>`. If the command dies from low memory, it says so and names the process that grew. If it is not sure, it says that.

## What the research shows

I built a throwaway probe in Rust. I ran forced kills with a 200 MB limit. One process held 60 MB, and a second one grew until the kernel killed it. Each case ran 20 times. A pass means the probe named the second one.

* At 10 ms between samples, it passed 60 of 60.
* At 50 ms, it passed 58 of 60.
* At 200 ms, slow growth passed 20 of 20, but both fast cases passed 0 of 20. It named the wrong process.
* One full scan took 197 microseconds with 68 processes, and 952 with 268.

So at 10 ms the scan alone uses about 2 percent of one core with 68 processes, and about 10 percent with 268.
The kernel also gives the largest peak of any finished child, through `getrusage`. In 2 of 5 runs at 200 ms, the samples saw 61 MB while the kernel saw 140 MB. This lets the tool catch its own miss and not blame the wrong process.
Limits of this test. It ran on one machine, kernel 6.18, with cgroup v1, as root. It did not test cgroup v2, a normal user, or the faster sampling rule below.

## Architecture

One Rust binary. The only crates are `libc`, `serde` and `serde_json`.

```
whykilled <command>
  runner    starts the command, passes signals, keeps the exit code
  sampler   reads /proc/PID/stat, builds the process tree
  evidence  reads the kernel kill counter and the kernel peak
  verdict   pure function, samples and evidence in, answer out
  report    short text on stderr, JSON file, one HTML file
```

`verdict` reads no files, so tests can feed it recorded data.

## Decisions

1. Read `/proc/PID/stat` only. One file gives parent, memory and start time.
2. Do not use `/proc/PID/task/TID/children`. The test kernel does not have it.
3. Set the tool as child subreaper, so orphan processes stay in its tree. See [the man page](https://man7.org/linux/man-pages/man2/PR_SET_CHILD_SUBREAPER.2const.html).
4. Identify a process by PID and start time, because Linux reuses PIDs.
5. Sample every 50 ms. Go to 10 ms when free memory in the limit drops under 25 percent. This is a starting guess, so measure it.
6. Raise `oom_score_adj` of the child to 500, so the kernel picks the command before the tool. This changes which process dies, so say it in the README and add `--no-bias`.
7. Find proof in `memory.events` on cgroup v2, `memory.oom_control` on v1, then `/proc/vmstat`. See [cgroup v2 docs](https://docs.kernel.org/admin-guide/cgroup-v2.html).
8. Do not create cgroups. [mstat](https://github.com/bpowers/mstat) does, and it needs root.
9. Write nothing to stdout. Scripts that read the command output must still work.

## Verdict rules

* Memory killed it. The command dies by SIGKILL or code 137, and the kill counter rises.
* Likely memory. The command dies the same way, no counter is readable, and memory is near the limit.
* Killed, cause unknown. No memory sign.
* Name a process only when its sampled peak is at least 80 percent of the kernel peak.
* Name a group when many processes with one name hold most of the memory together.
* Else say a process reached N MB between samples.

The counter covers the whole cgroup or machine, so another program can raise it. The report shows what the proof is.

## Report format

All agents use this. Do not change it without telling the others.

```json
{
  "command": "npm run build",
  "exit_code": 137,
  "signal": null,
  "verdict": "memory",
  "proof": "cgroup oom_kill rose by 1",
  "culprit": {"pid": 412, "cmd": "node build.js", "peak_mb": 1480},
  "kernel_peak_mb": 1502,
  "limit_mb": 2048,
  "sample_ms": 10,
  "timeline": [{"t_ms": 0, "total_mb": 40, "top": [{"pid": 412, "mb": 31}]}]
}
```

`verdict` is `memory`, `likely`, `unknown` or `ok`. `culprit` can be null.

## Subagent plan

Use 3 builders and 1 reviewer. The code is small, so more agents add merge work and cost. Each builder owns separate folders.

### Step 0, main agent, alone

1. Check the repo is empty. Set git name `Divyam Arora` and email `136164107+divyamarora595@users.noreply.github.com`.
2. Add `docs/brief.md`, this file as `docs/plan.md`, the license, the Cargo project, the report format and empty modules.
3. Commit. Builders start from this commit.

### Step 1, three builders in parallel

Give each one its own git worktree.

Builder A, core. Paste this.

> Read docs/plan.md. You own src/ except src/report.html. Build runner, sampler, evidence, verdict and text output. Follow the 9 decisions and the verdict rules. Write unit tests for verdict with recorded data. Keep the code small. Add no feature that the plan does not name. Done means cargo test passes, cargo clippy has no warnings, and exit codes and Ctrl C behave like the command alone. Report what you did not verify.

Builder B, kill tests. Paste this.

> Read docs/plan.md. You own tests/ and demo/. Write small programs that grow slowly, grow fast, grow all at once, and split memory across 8 processes. Add one that gets SIGKILL with no memory problem, and one that exits 137 by itself. Run each 20 times inside a memory limit, on cgroup v1 or v2, or with docker memory limits. Check the JSON report. Run mprof run --multiprocess on the same script and save its real output. Measure the extra CPU and run time. Never edit a number by hand.

Builder C, HTML report. Paste this.

> Read docs/plan.md. You own src/report.html. It is one offline file that reads the JSON report. Dark base, glass panels with 20px blur, coral accent, mono numbers. Show the verdict first, then the culprit, then one memory timeline with a text version. Full keyboard use, visible focus, reduced motion support, contrast 4.5 to 1 or better. No frameworks and no network calls. Use a sample file until real reports exist.

### Step 2, main agent

1. Merge A, then B, then C.
2. Run the kill tests. Pass bar, 0 wrong names in all runs, and a correct name in at least 95 percent of slow and fast runs. All at once cases can say unsure.
3. If the bar fails, stop. Change the sampler, or drop the project.

### Step 3, one fresh reviewer

Paste this.

> You did not write this code. Clone the repo fresh. Follow the README. Try to make whykilled blame the wrong process or claim a memory kill that did not happen. Check Ctrl C, pipes, exit codes, a command that does not exist, and secrets in command lines. Run an accessibility scan and Lighthouse on the HTML report and save the results in the repo. Report problems. Do not fix them.

### Step 4, main agent

1. Fix what the reviewer finds.
2. Take 4 to 6 real screenshots with Playwright.
3. Write the README with real numbers and the date. State where mprof and oom-tui do better.
4. Make 5 to 10 plain commits. No AI or session lines anywhere.
5. Do a final fresh clone run, then push.

## Risks

* The command line can hold tokens. Hide values after words like token, key and password, and say this is not complete.
* Memory totals count shared pages more than once. Call the total an upper limit.
* A tool that runs its own heap limit, like Node, can stop without a kernel kill. Say it is out of scope.
* Linux only.

## Before you start

Open a new chat that has `build-day-04` added. Attach this file, and say "Run this plan with subagents".
