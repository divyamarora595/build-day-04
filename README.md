<p align="center"><img src="assets/logo.svg" width="128" alt="whykilled logo, a memory line that crosses a limit and stops at a cross"></p>

# whykilled

**Your command died. See if memory killed it, and which process grew.**

[![ci](https://github.com/divyamarora595/whykilled/actions/workflows/ci.yml/badge.svg)](https://github.com/divyamarora595/whykilled/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-ff9280)](LICENSE)
![Linux](https://img.shields.io/badge/platform-Linux-9ecbff)
![Rust](https://img.shields.io/badge/built%20with-Rust-ffb547)

![The whykilled report saying memory killed the command, with the process and its peak](docs/screenshots/memory-kill-desktop.png)

## Why it exists

A build ends with `Killed` or code 137, and the terminal does not say why. You then read kernel logs, add swap or guess. whykilled runs your command, watches its processes, and tells you if memory killed it and which one grew.

## Install and run

You need Linux and [Rust](https://rustup.rs).

```sh
git clone https://github.com/divyamarora595/whykilled whykilled
cd whykilled
./install.sh
~/.local/bin/whykilled npm run build
```

## Use

```sh
whykilled python train.py
whykilled --no-bias make -j32
```

This is real output from a demo program inside a 200 MB limit.

```text
whykilled: `wk_slow2` was killed by the kernel for low memory (cgroup oom_kill rose by 1)
whykilled: grew most: wk_slow2 (pid 1229), peak 138 MB
whykilled: kernel peak 140 MB, limit 200 MB; totals count shared pages twice
whykilled: report in whykilled-report.html (command lines are redacted, not perfectly)
```

Exit code, input and output stay the same as the command alone. Messages go to stderr. A run that succeeds prints nothing, but it still writes the HTML and JSON reports.

## Features

**It names a group.** When many workers fill memory together, no single one is the cause. whykilled names the group and its total.

![Report naming eight workers as one group](docs/screenshots/group-culprit.png)

**It sees a killed child.** A build tool can survive while the kernel kills one of its workers. The exit code does not say so, but whykilled does.

![Report saying the command ended by itself but a process was killed for low memory](docs/screenshots/child-killed.png)

**It says when it does not know.** A kill with no memory sign gets the verdict unknown, and no process gets the blame.

![Report saying the command was killed and the cause is unknown](docs/screenshots/unknown-verdict.png)

**It stays out of the way.** A command that is not killed gets a plain report.

![Report for a command that was not killed](docs/screenshots/not-killed.png)

**The report works offline and from the keyboard.** It is one HTML file. Arrow keys read each sample on the chart, and a text version lists them all. It also fits a phone.

<img src="docs/screenshots/memory-kill-mobile.png" width="300" alt="The report at phone width">

## Verdicts

- `memory`, the command was killed and the kernel kill counter rose.
- `likely`, it was killed, no counter was readable, and memory was near the limit.
- `unknown`, it was killed with no sign of a memory kill, or the kernel killed another process.
- `child`, the command was not killed, but the kernel killed a process while your processes filled the limit. It needs a cgroup limit and your processes at 80 percent of it or more.
- `ok`, the command was not killed and there is no such sign.

By default whykilled raises `oom_score_adj` of your command by 500 above its own, and of its sampling process by 100, so the kernel picks your command first and the waiting process last. This can change which process the kernel kills. Use `--no-bias` to turn it off.

## How it compares

**[mprof](https://pypi.org/project/memory-profiler/)** records memory over a whole run for any program, killed or not. It has better plots and it runs on more than Linux. In our kill tests it showed a non zero exit line but did not say why the program died, and it lists children by PID. whykilled gives a verdict and the process name, and it added less CPU.

**[oom-tui](https://github.com/Ashfaaq98/oom-tui)** reads kernel logs after a kill, so it can explain kills of programs you did not wrap. whykilled cannot do that. oom-tui needs access to those logs. I read its page and did not run it.

## Numbers

Measured on Dec 10 2026, with a 200 MB limit.

On one machine with Linux 6.18, cgroup v1, 2 CPUs.

- Seven memory kill cases, 20 runs each, as root. It named the right process or group in 140 of 140.
- Two cases with no memory problem. It blamed nothing in 40 of 40.
- Five cases as a normal user, 10 runs each. 50 of 50 were right.
- Extra CPU on a 3 second job, 43 ms for one process and 82 ms for 64 children. mprof added 118 ms and 202 ms.

On GitHub runners with cgroup v2, as a normal user.

- Four cases, 20 runs each, in four CI runs. All 320 runs wrote a report and 0 named a wrong process. 17 of them were short reports that name no process.

The report.

- Accessibility scan with axe-core on six reports, 0 violations. Some contrast checks still need a manual look.
- Lighthouse on one report, performance 100, accessibility 100, best practices 100, SEO 91.

See [docs/benchmarks.md](docs/benchmarks.md) and [review/](review/).

## How it works

1. It splits into two processes. One only waits, so you still get a report if the other one is killed.
2. The other starts your command and becomes a child subreaper, so orphan processes stay in its tree.
3. It reads `/proc/PID/stat` every 50 ms, and every 10 ms when free memory gets low.
4. It reads the kernel kill counter. It creates no cgroups.
5. It compares its samples with the peak the kernel reports. If they do not agree, it does not name one process.

## Known limits

- Linux only.
- When the limit is full, the kernel can kill the sampling process too. You then get a short report with the verdict and no process name. It happened in 17 of 160 runs of two cases on GitHub runners.
- If the kernel kills the waiting process too, there is no report. This did not happen in 320 runs.
- On GitHub runners the kernel sometimes killed the parent after the child. The verdict is then `memory`, which is true, but not `child`.
- If whykilled starts with `oom_score_adj` at 1000, it cannot raise your command above itself.
- The tests on GitHub ran with systemd `OOMPolicy=continue`. Other settings are not tested.
- The kill counter covers the whole cgroup or machine, so another program can raise it.
- Memory totals count shared pages more than once, so they are an upper limit.
- A runtime with its own heap limit, like Node or Java, can stop with no kernel kill.
- Ctrl C does not reach a child that starts its own session.
- Secrets in command lines are hidden by pattern, and this is not complete. Read a report before you share it.
- The report was checked in Chromium only, not with a screen reader.

## Roadmap

These are ideas, not promises.

- Name the process in a short report too.
- Test on arm64 and inside containers.
- Check the report with a screen reader.

## Contributing

Run `make test` before you open a pull request. `sudo make kill-tests` runs the real kill cases.

## License

MIT, see [LICENSE](LICENSE).
