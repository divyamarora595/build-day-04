# Changelog

## 0.1.0 (2026-12-10)

First release. Runs a command, samples its process tree, reads the kernel kill counter,
names the process that grew, and writes a JSON and an HTML report.

- Verdict `child` for a killed process when the command itself survives.
- The chart draws the total of a group.
- The command's `oom_score_adj` stays above whykilled's, also where a CI runner sets 500.
- Sampling pauses right after a kill at a full limit.
- A second process only waits. If the sampler is killed, you get a short report and the same exit status.
