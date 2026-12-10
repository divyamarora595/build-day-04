<div align="center">

# whykilled

**Your command died. Find out if memory killed it, and which process grew.**

[![ci](https://github.com/divyamarora595/build-day-04/actions/workflows/ci.yml/badge.svg)](https://github.com/divyamarora595/build-day-04/actions/workflows/ci.yml)
[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![platform: Linux](https://img.shields.io/badge/platform-Linux-lightgrey.svg)
![built with Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)

<img src="docs/screenshots/memory-kill-desktop.png" alt="whykilled HTML report: Memory killed it, with the culprit and a memory timeline" width="760">

</div>

A build or job ends with `Killed` and exit code 137. Was it memory? Which of the 40 child
processes did it? `whykilled` runs your command, watches its whole process tree, reads the
kernel's own kill counter, and tells you. If it is not sure, it says that instead of guessing.

```console
$ whykilled ./build.sh
whykilled: `./build.sh` was killed by the kernel for low memory (cgroup oom_kill rose by 1)
whykilled: grew most: node build.js (pid 412), peak 1480 MB
whykilled: kernel peak 1502 MB, limit 2048 MB; totals count shared pages twice
whykilled: report in whykilled-report.html (command lines are redacted, not perfectly)
```

## Why use it

- **Proof, not a guess.** A memory verdict needs the kernel's kill counter to rise.
  A plain `kill -9` or `exit 137` is reported as unknown.
- **Names the right process.** In 20 runs of each of 6 kill cases it named the right one every
  time and a wrong one never. When a process was missed between samples it says so.
- **Drop-in.** Put it in front of any command. Exit code, stdout, stdin and Ctrl-C behave as
  with the command alone. Output goes to stderr only, and nothing is printed on success.
- **A report you can open.** Each run writes a JSON file and one offline HTML page with the
  verdict, the culprit and a memory timeline. No network, no framework.
- **Small and cheap.** One Rust binary, three crates. About 60 to 100 ms of extra CPU on a
  3 second job, less than half of `mprof`'s.

## Install

Linux only. Needs [Rust](https://rustup.rs). No root needed.

```sh
git clone https://github.com/divyamarora595/build-day-04 whykilled
cd whykilled
./install.sh        # puts whykilled in ~/.local/bin   (PREFIX=/usr/local to change)
```

Or: `cargo install --git https://github.com/divyamarora595/build-day-04`.
Remove it with `./install.sh --uninstall`.

## Quick start

```sh
whykilled npm run build
whykilled python train.py
whykilled --no-bias make -j32        # see the note on --no-bias below
```

Then open `whykilled-report.html`, or read `whykilled-report.json` in a script.

### Verdicts

| Verdict | Meaning |
|---|---|
| `memory` | Killed by SIGKILL (or exit 137) and the kernel kill counter rose. |
| `likely` | Killed the same way, no counter readable, memory was near the limit. |
| `unknown` | Killed, but no sign of a memory kill. Or another process was the one killed. |
| `ok` | The command was not killed. |

### About `--no-bias`

By default whykilled raises the command's `oom_score_adj` to 500, so when memory runs out the
kernel picks your command and not whykilled. **This can change which process the kernel
kills.** Pass `--no-bias` to leave it alone.

## What the report looks like

Real reports from the kill tests, taken with Playwright. The page is dark, works offline, and the
chart can be used from the keyboard (arrow keys, Page Up/Down, Home, End).

| A group of processes is named | Not sure, so it says so |
|---|---|
| ![8 workers named as a group](docs/screenshots/group-culprit.png) | ![Killed, cause unknown](docs/screenshots/unknown-verdict.png) |

| Command was not killed | Phone width |
|---|---|
| ![Not killed](docs/screenshots/not-killed.png) | <img src="docs/screenshots/memory-kill-mobile.png" width="260" alt="Report at phone width"> |

## How it works

1. Starts your command and sets itself as child subreaper, so orphaned processes stay in its tree.
2. Samples `/proc/PID/stat` for every descendant, every 50 ms, or every 10 ms when free memory in
   the limit drops under 25 percent. A process is its PID plus start time, because PIDs are reused.
3. Reads the kernel kill counter: `memory.events` (cgroup v2), `memory.oom_control` (cgroup v1),
   else `/proc/vmstat`. It creates no cgroups.
4. Compares its samples with the kernel's own peak (`getrusage`). It names a process only if it
   saw it at 80 percent or more of that peak, and it held 60 percent or more of the most memory
   the tree held at one moment. Three or more same-named processes that held memory at the same
   time are named as a group.

## Measured

On one machine, 2026-12-10: Linux 6.18, cgroup v1, root, 200 MB limit.

| Case, 20 runs each | Named right | Named wrong |
|---|---|---|
| slow growth, fast growth, with and without a 60 MB holder | 80 of 80 | 0 |
| 1 GB at once | 20 of 20 | 0 |
| 8 workers of 60 MB (named as a group) | 20 of 20 | 0 |
| killed with no memory problem (2 cases) | nobody blamed, 40 of 40 | 0 |

Full tables, overhead numbers, the comparison with `mprof`, and the independent review are in
[docs/benchmarks.md](docs/benchmarks.md). Not tested on cgroup v2, as a normal user, or on other kernels.

## Limits

- Command lines can hold secrets. Values after words like token, key and password, URL
  `user:pass@`, `-u user:pass`, `-pSECRET`, known token prefixes and `Authorization:` or `Cookie:`
  headers are hidden. **This is not complete.** Read the report before you share it.
- The kill counter covers the whole cgroup or machine, so another program can raise it.
  The report shows what the proof was.
- Memory totals count shared pages more than once, so they are an upper limit.
- A runtime with its own heap limit (Node, the JVM) can stop without a kernel kill. Out of scope.
- If your command survives and one of its children is OOM-killed, the verdict is `ok`.
- A child that moves itself into its own session is not reached by Ctrl-C forwarding.
- The report page was checked in Chromium only. Not tested in Firefox or Safari, with a screen
  reader, or in forced-colours mode.

## Develop

```sh
make test            # unit tests and clippy
sudo make kill-tests # the real kill suite; needs root and a writable memory cgroup
```

`src/` the tool, `src/report.html` the report page, `tests/` and `demo/` the kill tests,
`review/` the independent review, `docs/` the plan and report format.
See also the [changelog](CHANGELOG.md).

## License

[MIT](LICENSE)
