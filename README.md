# whykilled

Run `whykilled <command>`. If the command dies from low memory, it says so and
names the process that grew. If it is not sure, it says that. Linux only.

```
$ whykilled ./build.sh
...
whykilled: `./build.sh` was killed by the kernel for low memory (cgroup oom_kill rose by 1)
whykilled: grew most: node build.js (pid 412), peak 1480 MB
whykilled: kernel peak 1502 MB, limit 2048 MB; totals count shared pages twice
whykilled: report in whykilled-report.html (command lines are redacted, not perfectly)
```

The exit code, stdout and stdin are those of the command. Whykilled prints only
to stderr, and prints nothing when the command was not killed. Each run writes
`whykilled-report.json` and `whykilled-report.html` (one offline file, no network) into the
current directory.

## Build

```
cargo build --release      # needs libc, serde, serde_json only
target/release/whykilled sleep 1
```

## How it decides

- It samples `/proc/PID/stat` of the command and every descendant (it makes itself
  child subreaper, so orphans stay in the tree). A process is its PID plus start time.
- Every 50 ms, or every 10 ms when free memory in the limit is under 25 percent.
- Proof comes from the kernel kill counter: `memory.events` (cgroup v2),
  `memory.oom_control` (cgroup v1), else `/proc/vmstat`. It creates no cgroups.
- The kernel's own peak (`getrusage`) is used to catch a miss: a process is named only
  if its sampled peak is at least 80 percent of the kernel peak, and it held at least
  60 percent of the most memory the tree held at one moment.
- A group of at least 3 same-named processes is named when they held most of the memory
  **at the same time**.
- Verdicts: `memory` (killed by SIGKILL / 137 and the counter rose), `likely` (no counter
  readable, memory near the limit), `unknown` (killed, no memory sign), `ok`.
- If the counter rose but this command's memory stayed under half the limit, the verdict
  is `unknown`: another process in the same cgroup was probably the one killed.

By default the command's `oom_score_adj` is raised to 500 so the kernel picks the
command before whykilled. **This changes which process the kernel kills.** Use `--no-bias` to
turn it off.

## Measured, 2026-12-10

Machine: kernel 6.18.44, 4 CPUs, **cgroup v1, root**, 200 MB memory limit. One machine only.
Nothing here was run on cgroup v2, as a normal user, or on another kernel.

Kill tests, 20 runs per case (`tests/run_kills.sh`, results in `tests/results/`):

| case | named correctly | named wrong | verdict |
|---|---|---|---|
| slow growth | 20/20 | 0 | memory |
| fast growth | 20/20 | 0 | memory |
| slow growth + 60 MB holder | 20/20 | 0 | memory |
| fast growth + 60 MB holder | 20/20 | 0 | memory |
| 1 GB at once | 20/20 | 0 | memory |
| 8 workers of 60 MB | 20/20 (group) | 0 | memory |
| SIGKILL, no memory problem | nobody blamed 20/20 | 0 | unknown |
| exits 137 by itself | nobody blamed 20/20 | 0 | unknown |

Extra cost on a 3 second job (median of 10 runs, `tests/overhead.py`):

| load | whykilled extra CPU | mprof extra CPU | whykilled extra wall | mprof extra wall |
|---|---|---|---|---|
| 1 process | 64 ms | 146 ms | 3.9 ms | 137 ms |
| 64 children | 99 ms | 221 ms | 1.2 ms | 184 ms |

## Where mprof and oom-tui do better

- `mprof run --multiprocess` plots memory over the whole run for any program, killed or not,
  and has a mature plotting UI. It also works on macOS. Whykilled keeps only the
  top 3 processes per sample and is Linux only.
- In the same kill tests mprof printed a non-zero exit line in 20 of 20 runs of every case
  (including the two with no memory problem) and never said why the program died. It shows
  series by PID, not by command name.
- I did not run oom-tui, so I make no measured claim about it. It reads the machine
  continuously, which whykilled does not: whykilled only runs while your command runs.

## Limits and known risks

- The command line may hold secrets. Values after words like token, key, password, URL
  `user:pass@`, `-u user:pass`, `-pSECRET`, known token prefixes and `Authorization:`/`Cookie:`
  headers are hidden. **This is not complete.** Read the report before you share it.
- The kill counter covers the whole cgroup or machine, so another program can raise it.
  The report shows what the proof was.
- Totals count shared pages more than once, so they are an upper limit.
- A tool with its own heap limit (Node, the JVM) can stop without a kernel kill. Out of scope.
- If your command survives and a child is OOM-killed (for example `make` after a compiler
  dies), the exit code is not 137 and the verdict is `ok`.
- A child that moves itself into its own session is not reached by Ctrl-C forwarding.
- The HTML page was checked in Chromium only (see below). Not tested in Firefox or Safari,
  with a screen reader, in forced-colours mode, or with touch.

## Review

A fresh reviewer tried to break it. Findings and the files are in `review/`
(`REVIEW.md`). Two high findings (wrong group name from sequential workers, a memory verdict
caused by an unrelated kill in the same cgroup), the redaction gaps, and the Ctrl-C exit
status were fixed. Not fixed: the exit-code limit above and the own-session child.
After the fixes: axe-core 4.14.1 found 0 violations on six reports (some contrast checks are
"incomplete" and need a manual look), and Lighthouse on a real report scored performance 1,
accessibility 1, best practices 1, SEO 0.91 (`review/lighthouse-after-fixes.json`).

## Screenshots

Real reports from the kill tests, taken with Playwright, in `docs/screenshots/`.

![memory kill](docs/screenshots/memory-kill-desktop.png)

## Layout

`src/` the tool, `src/report.html` the report page, `tests/` kill tests and measurements,
`demo/` the programs the tests kill, `docs/` the plan and the shared interface.
