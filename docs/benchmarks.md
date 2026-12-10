# Benchmarks and review

## Measured, 2026-12-10

Machine: kernel 6.18.44, 2 CPUs, **cgroup v1**, 200 MB memory limit.

Kill tests as root, 20 runs per case (`tests/run_kills.sh`):

| case | named correctly | named wrong | verdict |
|---|---|---|---|
| slow growth | 20/20 | 0 | memory |
| fast growth | 20/20 | 0 | memory |
| slow growth + 60 MB holder | 20/20 | 0 | memory |
| fast growth + 60 MB holder | 20/20 | 0 | memory |
| 1 GB at once | 20/20 | 0 | memory |
| 8 workers of 60 MB | 20/20 (group) | 0 | memory |
| child killed, command survives | 20/20 | 0 | child |
| SIGKILL, no memory problem | nobody blamed 20/20 | 0 | unknown |
| exits 137 by itself | nobody blamed 20/20 | 0 | unknown |

As a normal user, 10 runs each of slow growth, holder, 8 workers, surviving command and
SIGKILL, 50 of 50 were right.

GitHub runners, kernel 7.0, **cgroup v2**, normal user (`kill-test` job in CI), two runs of
commit "Drop a scan when a kill lands during it", 20 runs per case in each:

| case | right | wrong | no report |
|---|---|---|---|
| slow growth + 60 MB holder | 35/40 | 0 | 5 |
| 8 workers of 60 MB | 40/40 | 0 | 0 |
| child killed, command survives | 38/40 (child or memory) | 0 | 2 |
| SIGKILL, no memory problem | 40/40 | 0 | 0 |

The kernel log showed why a report was missing. whykilled needed kernel memory right after a
kill, while the memory of the dead process was still counted, and the kernel killed again
until only whykilled was left. Pausing the sampler after a kill, and dropping a scan when a
kill lands during it, did not stop this. The number of missing reports changes a lot from run
to run, so these runs show no clear effect from either change.

Extra cost on a 3 second job (median of 10 runs, `tests/overhead.py`):

| load | whykilled extra CPU | mprof extra CPU | whykilled extra wall | mprof extra wall |
|---|---|---|---|---|
| 1 process | 52 ms | 129 ms | 3.1 ms | 128 ms |
| 64 children | 104 ms | 201 ms | 3.6 ms | 136 ms |

## Where mprof and oom-tui do better

- `mprof run --multiprocess` plots memory over the whole run for any program, killed or not,
  and has a mature plotting UI. It also works on macOS. Whykilled keeps only the
  top 3 processes per sample and is Linux only.
- In the same kill tests mprof printed a non-zero exit line in 20 of 20 runs of every case
  (including the two with no memory problem) and never said why the program died. It shows
  series by PID, not by command name.
- I did not run oom-tui, so I make no measured claim about it. It reads existing kernel logs,
  so it can explain kills of programs that whykilled did not run.


## Review

A fresh reviewer tried to break it. Findings and the files are in [`review/`](../review/)
(`REVIEW.md`). Two high findings (wrong group name from sequential workers, a memory verdict
caused by an unrelated kill in the same cgroup), the redaction gaps, and the Ctrl-C exit
status were fixed. Not fixed: the exit-code and own-session limits listed under Limits in the [README](../README.md).
After the fixes: axe-core 4.14.1 found 0 violations on six reports (some contrast checks are
"incomplete" and need a manual look), and Lighthouse on a real report scored performance 1,
accessibility 1, best practices 1, SEO 0.91 (`../review/lighthouse-after-fixes.json`).

