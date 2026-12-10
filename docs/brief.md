# whykilled

Run `whykilled <command>`. If the command dies from low memory, it says so and
names the process that grew. If it is not sure, it says that. Linux only.

The full plan is in [plan.md](plan.md).

## Shared interface

These points fill gaps in the plan. The report types are in `src/report.rs`.

- Each run writes `whykilled-report.json` and `whykilled-report.html` into the
  current directory.
- `src/report.html` holds the text `__REPORT_JSON__` once, inside
  `<script type="application/json" id="report-data">`. The binary replaces it
  with the report JSON, with every `<` written as its JSON unicode escape
  (a backslash, then `u003c`), so a command line cannot close the script tag.
- `exit_code` is the code `whykilled` exits with (128 + N after signal N).
  `signal` is the signal that ended the command itself, else null.
- For a group, `culprit.pid` is the largest member, `culprit.cmd` is the shared
  name with the member count, and `culprit.peak_mb` is the group total.
- A null `culprit` with a memory verdict means no process can be named.
- `limit_mb` is null when there is no memory limit.
- `timeline` holds at most 2000 points.

`docs/sample-report.json` is made up, for building the HTML page only.
