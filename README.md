<p align="center"><img src="assets/logo.svg" width="128" alt="whykilled logo, a memory line that crosses a limit and stops at a cross"></p>

# whykilled

**Your command died. See if memory killed it, and which process grew.**

[![ci](https://github.com/divyamarora595/build-day-04/actions/workflows/ci.yml/badge.svg)](https://github.com/divyamarora595/build-day-04/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-ff9280)](LICENSE)
![Linux](https://img.shields.io/badge/platform-Linux-9ecbff)
![Rust](https://img.shields.io/badge/built%20with-Rust-ffb547)

![The whykilled report saying memory killed the command, with the process and its peak](docs/screenshots/memory-kill-desktop.png)

## Why it exists

A build ends with `Killed` or code 137, and the terminal does not say why. You then read kernel logs, add swap or guess. whykilled runs your command, watches its processes, and tells you if memory killed it and which one grew.

## Install and run

You need Linux and [Rust](https://rustup.rs).

```sh
git clone https://github.com/divyamarora595/build-day-04 whykilled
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
- `ok`, the command was not killed.

By default whykilled raises `oom_score_adj` of your command to 500, so the kernel picks it before whykilled. This can change which process the kernel kills. Use `--no-bias` to turn it off.

## How it compares

**[mprof](https://pypi.org/project/memory-profiler/)** records memory over a whole run for any program, killed or not. It has better plots and it runs on more than Linux. In our kill tests it showed a non zero exit line but did not say why the program died, and it lists children by PID. whykilled gives a verdict and the process name, and it used less than half of the extra CPU.

**[oom-tui](https://github.com/Ashfaaq98/oom-tui)** reads kernel logs after a kill, so it can explain kills of programs you did not wrap. whykilled cannot do that. oom-tui needs access to those logs. I read its page and did not run it.

## Numbers

Measured on Dec 10 2026, on one machine with Linux 6.18, cgroup v1, as root, with a 200 MB limit.

- Six memory kill cases, 20 runs each. It named the right process or group in 120 of 120.
- Two cases with no memory problem. It blamed nothing in 40 of 40.
- Extra CPU on a 3 second job, 64 ms for one process and 99 ms for 64 children. mprof added 146 ms and 221 ms.
- Accessibility scan with axe-core on six reports, 0 violations. Some contrast checks still need a manual look.
- Lighthouse on one report, performance 100, accessibility 100, best practices 100, SEO 91.

See [docs/benchmarks.md](docs/benchmarks.md) and [review/](review/).

## How it works

1. It starts your command and becomes a child subreaper, so orphan processes stay in its tree.
2. It reads `/proc/PID/stat` every 50 ms, and every 10 ms when free memory gets low.
3. It reads the kernel kill counter. It creates no cgroups.
4. It compares its samples with the peak the kernel reports. If they do not agree, it does not name one process.

## Known limits

- Linux only. Not tested on cgroup v2, as a normal user, or on other kernels.
- The kill counter covers the whole cgroup or machine, so another program can raise it.
- Memory totals count shared pages more than once, so they are an upper limit.
- A runtime with its own heap limit, like Node or Java, can stop with no kernel kill.
- If your command survives and the kernel kills one of its children, the verdict is `ok`.
- Ctrl C does not reach a child that starts its own session.
- Secrets in command lines are hidden by pattern, and this is not complete. Read a report before you share it.
- The report was checked in Chromium only, not with a screen reader.

## Roadmap

These are ideas, not promises.

- Test on cgroup v2 and as a normal user.
- Report a killed child even when the command survives.
- Draw the group total as its own line on the chart.

## Contributing

Run `make test` before you open a pull request. `sudo make kill-tests` runs the real kill cases.

## License

MIT, see [LICENSE](LICENSE).
