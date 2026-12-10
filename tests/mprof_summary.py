"""Summarise tests/run_mprof.sh output: what `mprof run --multiprocess` shows per case."""
import json, os, re, statistics, sys

d = sys.argv[1]
# which series a human would have to blame for each case: the main process or a child
EXPECT = {"slow": "main", "fast": "main", "slow2": "main", "fast2": "main",
          "burst": "main", "split8": "child", "sigkill": None, "exit137": None}
rows, order = {}, []
for line in open(os.path.join(d, "runs.jsonl")):
    r = json.loads(line)
    c = r["case"]
    if c not in rows:
        order.append(c)
        rows[c] = dict(runs=0, oom=0, said_exit=0, peaks=[], owner_ok=0, dat=0, said_oom=0)
    s = rows[c]
    s["runs"] += 1
    s["oom"] += r["oom_delta"] > 0
    rd = os.path.join(d, "%s-%d" % (c, r["run"]))
    out = open(os.path.join(rd, "mprof.out"), errors="replace").read()
    s["said_exit"] += "non-zero exit code" in out
    s["said_oom"] += bool(re.search(r"oom|out of memory|memory limit", out, re.I))
    main, kids = 0.0, {}
    try:
        for ln in open(os.path.join(rd, "run.dat")):
            p = ln.split()
            if p and p[0] == "MEM":
                main = max(main, float(p[1]))
            elif p and p[0] == "CHLD":
                kids[p[1]] = max(kids.get(p[1], 0.0), float(p[2]))
        s["dat"] += 1
    except OSError:
        continue
    big_kid = max(kids.values(), default=0.0)
    s["peaks"].append((main, big_kid, len(kids)))
    owner = "main" if main >= big_kid else "child"
    if EXPECT[c] is None or owner == EXPECT[c]:
        s["owner_ok"] += 1

hdr = "%-8s %4s %5s %8s %7s %14s %13s %9s" % (
    "case", "runs", "oom", "mprof_rc", "dat", "main_peak_MiB", "bigchild_MiB", "owner_ok")
print(hdr); print("-" * len(hdr))
for c in order:
    s = rows[c]
    med = lambda i: statistics.median(p[i] for p in s["peaks"]) if s["peaks"] else float("nan")
    print("%-8s %4d %5d %8d %7d %14.0f %13.0f %9d" % (
        c, s["runs"], s["oom"], s["said_exit"], s["dat"], med(0), med(1), s["owner_ok"]))
print("""
oom      runs where the kernel oom_kill counter rose.
mprof_rc runs where mprof printed a non-zero-exit-code line (it never says why).
main_peak_MiB / bigchild_MiB   median over runs of the highest sample of the main series
         and of the biggest single child series, as written to the .dat file.
owner_ok runs where the biggest series is the one belonging to the real culprit
         (main for slow/fast/slow2/fast2/burst, a child for split8, always for sigkill/exit137).
         mprof shows series by pid, not by command name.
Runs where mprof's output mentioned memory/oom words: %d
""" % sum(s["said_oom"] for s in rows.values()))
