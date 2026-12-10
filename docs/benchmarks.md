# Benchmarks and review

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


## Review

A fresh reviewer tried to break it. Findings and the files are in [`review/`](../review/)
(`REVIEW.md`). Two high findings (wrong group name from sequential workers, a memory verdict
caused by an unrelated kill in the same cgroup), the redaction gaps, and the Ctrl-C exit
status were fixed. Not fixed: the exit-code and own-session limits listed under Limits in the [README](../README.md).
After the fixes: axe-core 4.14.1 found 0 violations on six reports (some contrast checks are
"incomplete" and need a manual look), and Lighthouse on a real report scored performance 1,
accessibility 1, best practices 1, SEO 0.91 (`../review/lighthouse-after-fixes.json`).

