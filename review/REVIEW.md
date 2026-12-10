# Fresh review of whykilled (branch feat/whykilled-oqv0av, ccab5e8)

Machine: cgroup v1, root, 4 cores. Repro scripts are in repro/ (they expect
symlinks /tmp/rv/worker, /tmp/rv/grower, /tmp/rv/holder -> python3, and
incg.sh LIMIT_MB cmd... which runs cmd in a fresh memory cgroup).

## Ranked problems
1. HIGH  Wrong process blamed: many short-lived same-name children are named a "group".
   `incg.sh 200 whykilled bash seq.sh` (30 sequential 12 MB `worker`s, then one `grower`
   that really hit the limit) -> "grew most: worker x30, peak 691 MB" (limit 200 MB).
   Cause: verdict.rs name_culprit sums the peaks of every process ever seen, not
   simultaneous memory.
2. HIGH  Claims a memory kill that did not happen. Any oom_kill in the same cgroup (or
   machine, /proc/vmstat fallback) makes verdict=memory. `incg.sh 200 bash fa.sh`
   (command does `kill -9 $$`, an unrelated process in the cgroup is OOM-killed) ->
   "killed by the kernel for low memory", while kernel peak is 1 MB of 200 MB.
3. MEDIUM Secrets leak through redact() into JSON/HTML/stderr: `scheme://user:pw@host`,
   `-u user:pw`, `-pSECRET`, `-p SECRET`, `--pwd`, `--credentials`, `--sk`, `Authorization: Basic X`
   (only "Basic" is hidden, X leaks), `Cookie: session=X`, bare tokens (ghp_...),
   `--token --verbose SECRET`, `TOKEN = SECRET`. Run repro/red.py with PATH shims.
   Redaction also collapses whitespace in the command.
4. MEDIUM Ctrl-C: wrapper exits 130 instead of re-raising SIGINT, so an enclosing shell
   does not abort: `bash -c 'whykilled sleep 30; echo AFTER'` + Ctrl-C prints AFTER (bare
   bash does not). Repro: repro/pty_ctrlc.py. (Ctrl-C itself reaches the child and ends it
   in 1 s; a child in its own session is never signalled and whykilled just hangs.)
5. MEDIUM Child OOM-killed but the command exits 1/2 (make, npm): verdict "ok", proof
   "the command was not killed by SIGKILL", although the counter rose and "Killed" was printed.
   Silent, no summary. Matches the plan's rule but is a common real case.
6. LOW   "grew most" names the largest process, not the one that grew. With a 150 MB
   holder plus a growing process the message "a process reached 206 MB between samples"
   appears while the sampler saw 194 MB (leak.sh).
7. LOW   Lighthouse on the unmodified report fails with NO_FCP (the `.panel` rise animation
   starts at opacity 0 under headless). With --force-prefers-reduced-motion it scores
   perf 1, a11y 1, best-practices 1, SEO 0.82 (no meta description).
8. LOW   Chart keys inverted: PageUp moves to later samples and PageDown to earlier.
9. LOW   Raw control characters (ESC sequences) from the command line are printed to stderr.
10. LOW  Failed spawn (command not found) leaves an old whykilled-report.* in place;
    `--version` and `-x` are run as commands ("command not found").

## Checked and fine
Stdout passthrough (5 MB random binary via pipe is byte-identical, stdout stays empty of tool text),
stdin pipe, `yes | head -1` (141), exit codes (0,1,3,143,139,137, 300->44, 127, 126, 2),
closed stdout/stderr, timeline cap (110 s run -> 1068 points), cargo test/clippy.
HTML: no console errors, no network requests, CSP set, XSS payload
(`</script><img src=x onerror=...>` and `"><svg onload=...>` in command and culprit)
did not run and created no nodes (repro/pw.js, playwright-results.json). Keyboard: chart is
focusable, arrows/Home/End work, visible 3 px focus outline, details toggle works, no
horizontal scroll at 320 px. axe-core 4.14.1 (wcag2a/aa/21/22aa + best-practice):
0 violations on 6 reports once the entry animation has finished (axe run immediately
after load reports false contrast failures mid-animation); 5-9 color-contrast checks per page
are "incomplete" (text over the gradient/blur) and need a manual look.
