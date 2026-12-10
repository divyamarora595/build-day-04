"""Read <dir>/runs.jsonl and the per-run whykilled-report.json files; print a table.

Usage: summarize.py RESULTS_DIR [LIMIT_MB]
Exit 1 if any case misses the pass bar.
"""
import json, os, re, sys

d = sys.argv[1]
bare = "bare" in os.path.basename(d.rstrip("/"))

# case -> (regex for the right culprit name, must_name, kind)
#   must_name: correct name needed in >=95% of runs; otherwise "unsure" is fine
#   kind "kill": a memory kill is expected. kind "nomem": no memory claim allowed.
CASES = {
    "slow":    (r"\bwk_slow\b",   True,  "kill"),
    "fast":    (r"\bwk_fast\b",   True,  "kill"),
    "slow2":   (r"\bwk_slow2\b",  True,  "kill"),
    "fast2":   (r"\bwk_fast2\b",  True,  "kill"),
    "burst":   (r"\bwk_burst\b",  False, "kill"),
    "split8":  (r"\bwk_worker\b", False, "kill"),   # a group of workers also counts
    "survive": (r"\bwk_slow\b",   True,  "kill"),   # command lives, its child is killed
    "sigkill": (None,             False, "nomem"),
    "exit137": (None,             False, "nomem"),
}

order = []
rows = {}
for line in open(os.path.join(d, "runs.jsonl")):
    r = json.loads(line)
    c = r["case"]
    if c not in rows:
        order.append(c)
        rows[c] = dict(runs=0, ok=0, wrong=0, unsure=0, noreport=0, oom=0, rc137=0,
                       falsemem=0, verdicts={})
    s = rows[c]
    s["runs"] += 1
    s["oom"] += r["oom_delta"] > 0
    s["rc137"] += r["rc"] == 137
    if bare:
        continue
    rp = os.path.join(d, "%s-%d" % (c, r["run"]), "whykilled-report.json")
    try:
        rep = json.load(open(rp))
    except Exception:
        s["noreport"] += 1
        continue
    v = rep.get("verdict")
    s["verdicts"][v] = s["verdicts"].get(v, 0) + 1
    cul = rep.get("culprit")
    pat, _, kind = CASES[c]
    if kind == "nomem" and v in ("memory", "likely"):
        s["falsemem"] += 1
    if c == "survive" and v != "child":
        s["unsure"] += 1
    elif cul is None:
        s["unsure"] += 1
        if kind == "nomem":
            s["ok"] += 1   # naming nobody is the right answer here
    elif pat and re.search(pat, cul.get("cmd", "")):
        s["ok"] += 1
    else:
        s["wrong"] += 1

def pct(a, b):
    return "%3d%%" % round(100.0 * a / b) if b else "  - "

failed = False
if bare:
    print("%-8s %5s %8s %8s" % ("case", "runs", "oom_kill", "exit137"))
    for c in order:
        s = rows[c]
        print("%-8s %5d %8d %8d" % (c, s["runs"], s["oom"], s["rc137"]))
    print("\nbare mode: expected oom_kill = runs for kill cases, 0 for sigkill/exit137")
    for c in order:
        want = 0 if CASES[c][2] == "nomem" else rows[c]["runs"]
        if rows[c]["oom"] != want:
            failed = True
            print("FAIL", c)
else:
    hdr = "%-8s %4s %7s %6s %7s %5s %5s | %s | %s" % (
        "case", "runs", "correct", "wrong", "unsure", "noRep", "oom", "verdicts", "result")
    print(hdr)
    print("-" * len(hdr))
    for c in order:
        s = rows[c]
        _, must, kind = CASES[c]
        passed = s["wrong"] == 0 and s["noreport"] == 0 and s["falsemem"] == 0
        if must:
            passed = passed and s["ok"] * 100 >= 95 * s["runs"]
        if kind == "kill":
            passed = passed and s["oom"] == s["runs"]
        failed |= not passed
        vs = " ".join("%s=%d" % kv for kv in sorted(s["verdicts"].items())) or "-"
        print("%-8s %4d %4d %s %6d %7d %5d %5d | %s | %s%s" % (
            c, s["runs"], s["ok"], pct(s["ok"], s["runs"]), s["wrong"], s["unsure"],
            s["noreport"], s["oom"], vs, "PASS" if passed else "FAIL",
            " (false memory claim x%d)" % s["falsemem"] if s["falsemem"] else ""))
    print("\ncorrect = right process named (nomem cases: nobody named); wrong = another name;")
    print("unsure = culprit null; oom = runs where the cgroup oom_kill counter rose.")
    print("Bar: wrong = 0 everywhere; correct >= 95% for slow, fast, slow2, fast2.")
print("OVERALL:", "FAIL" if failed else "PASS")
sys.exit(1 if failed else 0)
