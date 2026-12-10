"""Measure the extra CPU and wall time of whykilled (and mprof) over the bare command.

  python3 tests/overhead.py [N]      default N=10; WHYKILLED=path (default target/release/whykilled)

Workloads (no memory limit, nothing gets killed, about 3 s each):
  wk_work   one process, 1 MB, short CPU bursts
  wk_tree   64 such processes under one parent (65 in total)
Modes are interleaved per round to even out drift. CPU = user+sys of the whole
process tree, from wait4 rusage. Writes tests/results/overhead-<time>/{runs.json,table.txt}.
"""
import json, os, shutil, statistics, subprocess, sys, tempfile, time, datetime

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.dirname(here)
n = int(sys.argv[1]) if len(sys.argv) > 1 else 10
wk = os.environ.get("WHYKILLED", os.path.join(root, "target/release/whykilled"))
bindir = os.path.join(root, "demo/bin")
mprof = shutil.which("mprof")
modes = {"bare": lambda p: [p], "whykilled": lambda p: [wk, p]}
if mprof:
    modes["mprof"] = lambda p: [mprof, "run", "--multiprocess", "-o", "run.dat", p]
if not os.path.exists(wk):
    sys.exit("whykilled binary not found: %s (set WHYKILLED)" % wk)
subprocess.run([os.path.join(root, "demo/build.sh")], check=True, capture_output=True)

def one(argv):
    d = tempfile.mkdtemp()
    t0 = time.perf_counter()
    p = subprocess.Popen(argv, cwd=d, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    _, status, ru = os.wait4(p.pid, 0)
    wall = time.perf_counter() - t0
    shutil.rmtree(d, ignore_errors=True)
    return wall, ru.ru_utime + ru.ru_stime, os.waitstatus_to_exitcode(status)

res = {}
for w in ("wk_work", "wk_tree"):
    path = os.path.join(bindir, w)
    for r in range(n):
        for m, mk in modes.items():
            wall, cpu, rc = one(mk(path))
            res.setdefault(w, {}).setdefault(m, []).append(dict(wall=wall, cpu=cpu, rc=rc))

out = os.path.join(here, "results", "overhead-" + datetime.datetime.now(datetime.UTC).strftime("%Y%m%dT%H%M%SZ"))
os.makedirs(out)
json.dump(res, open(os.path.join(out, "runs.json"), "w"), indent=1)
lines = ["runs per cell: %d, kernel %s, %d cpus" % (n, os.uname().release, os.cpu_count()),
         "%-8s %-10s %10s %10s %10s %10s %6s" % ("load", "mode", "wall_med_s", "cpu_med_s", "d_wall_ms", "d_cpu_ms", "bad_rc")]
for w, ms in res.items():
    med = lambda m, k: statistics.median(x[k] for x in ms[m])
    for m in ms:
        bad = sum(x["rc"] != 0 for x in ms[m])
        lines.append("%-8s %-10s %10.3f %10.3f %10.1f %10.1f %6d" % (
            w, m, med(m, "wall"), med(m, "cpu"),
            1000 * (med(m, "wall") - med("bare", "wall")),
            1000 * (med(m, "cpu") - med("bare", "cpu")), bad))
lines.append("d_* = median of the mode minus median of bare. bad_rc = runs with a non-zero exit code.")
open(os.path.join(out, "table.txt"), "w").write("\n".join(lines) + "\n")
print("\n".join(lines))
