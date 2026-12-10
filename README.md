# whykilled

[![ci](https://github.com/divyamarora595/build-day-04/actions/workflows/ci.yml/badge.svg)](https://github.com/divyamarora595/build-day-04/actions/workflows/ci.yml)
[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![platform: Linux](https://img.shields.io/badge/platform-Linux-lightgrey.svg)

**Find out why your command died.** Run `whykilled <command>`. If low memory killed it,
it says so and names the process that grew. If it is not sure, it says that.

```
$ whykilled ./build.sh
...
whykilled: `./build.sh` was killed by the kernel for low memory (cgroup oom_kill rose by 1)
whykilled: grew most: node build.js (pid 412), peak 1480 MB
whykilled: kernel peak 1502 MB, limit 2048 MB; totals count shared pages twice
whykilled: report in whykilled-report.html (command lines are redacted, not perfectly)
```

![The HTML report for a memory kill: verdict, culprit and memory timeline](docs/screenshots/memory-kill-desktop.png)

## Screenshots

Real reports from the kill tests, taken with Playwright. Dark, offline, keyboard-friendly.

| A group of processes is named | Not sure, so it says so |
|---|---|
| ![8 workers named as a group](docs/screenshots/group-culprit.png) | ![Killed, cause unknown](docs/screenshots/unknown-verdict.png) |

| Command was not killed | Phone width |
|---|---|
| ![Not killed](docs/screenshots/not-killed.png) | <img src="docs/screenshots/memory-kill-mobile.png" width="300" alt="Report at phone width"> |

The timeline chart is keyboard-operable: select it, then use the arrow keys, Page Up, Page Down, Home and End.

![Timeline with keyboard focus](docs/screenshots/chart-keyboard-focus.png)

## Install

Linux only. Needs [Rust](https://rustup.rs). No root needed.

```
git clone https://github.com/divyamarora595/build-day-04 whykilled
cd whykilled
./install.sh              # installs to ~/.local/bin; PREFIX=/usr/local for another place
```

Or with cargo: `cargo install --git https://github.com/divyamarora595/build-day-04`.
Remove it with `./install.sh --uninstall`.

## Use

```
whykilled [--no-bias] [--] <command> [args...]
```

Put it in front of any command: `whykilled npm run build`, `whykilled python train.py`.

- The exit code, stdout, stdin and Ctrl-C behave as with the command alone.
  Whykilled prints only to stderr, and prints nothing when the command was not killed.
- Each run writes `whykilled-report.json` and `whykilled-report.html` (one offline file,
  no network) in the current directory.
- By default the command's `oom_score_adj` is raised to 500, so the kernel picks the
  command before whykilled. **This changes which process the kernel kills.** Pass
  `--no-bias` to turn it off.

### Verdicts

| verdict | meaning |
|---|---|
| `memory` | killed by SIGKILL (or exit 137) and the kernel kill counter rose |
| `likely` | killed the same way, no counter readable, memory near the limit |
| `unknown` | killed, no sign of a memory kill (or another process was the one killed) |
| `ok` | not killed |

A process is named only when whykilled saw it near its real peak. Otherwise it says
that a process reached N MB between samples, and does not guess.

## How it works

- Samples `/proc/PID/stat` of the command and every descendant (it sets itself as child
  subreaper, so orphans stay in the tree). A process is its PID plus start time.
- Every 50 ms, or every 10 ms when free memory in the limit is under 25 percent.
- Proof comes from `memory.events` (cgroup v2), `memory.oom_control` (cgroup v1), else
  `/proc/vmstat`. It creates no cgroups.
- The kernel's own peak (`getrusage`) catches a miss: a process is named only if its
  sampled peak is at least 80 percent of the kernel peak and it held at least 60 percent
  of the most memory the tree held at one moment. A group of 3 or more same-named
  processes is named when they held most of the memory at the same time.

## Limits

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
- The HTML page was checked in Chromium only ([review](docs/benchmarks.md#review)). Not tested in Firefox or Safari,
  with a screen reader, in forced-colours mode, or with touch.

## More

- [Benchmarks, kill tests and review results](docs/benchmarks.md)
- [Plan](docs/plan.md) and [report format](docs/brief.md)
- Contributing: `make test`; `sudo make kill-tests` runs the real kill suite (needs root and a
  writable memory cgroup). Layout: `src/` the tool, `src/report.html` the report page, `tests/`
  and `demo/` the kill tests, `review/` the independent review.
- [Changelog](CHANGELOG.md) · [MIT license](LICENSE)
