#!/bin/bash
# Run `mprof run --multiprocess` on the same demo cases, inside the same kind of
# memory cgroup as run_kills.sh, and save its real output.
#
#   tests/run_mprof.sh [N]     default N=5
#
# Needs: pip install memory_profiler. Env: CASES, LIMIT_MB, RESULTS as in run_kills.sh.
# Writes per run: mprof.out (its stdout+stderr), run.dat, peak.txt; then table.txt.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(dirname "$HERE")
N=${1:-5}
CASES=${CASES:-"slow fast slow2 fast2 burst split8 sigkill exit137"}
LIMIT_MB=${LIMIT_MB:-200}
LIMIT=$((LIMIT_MB * 1024 * 1024))
RESULTS=${RESULTS:-$HERE/results/mprof-$(date -u +%Y%m%dT%H%M%SZ)}
CG_NAME=whykilled-mprof-$$
command -v mprof >/dev/null || { echo "mprof not found: pip install memory_profiler" >&2; exit 2; }
[ "$(id -u)" = 0 ] || { echo "run as root" >&2; exit 2; }
"$ROOT/demo/build.sh" >/dev/null 2>&1 || exit 2
BIN=$ROOT/demo/bin

if [ -f /sys/fs/cgroup/cgroup.controllers ] && grep -qw memory /sys/fs/cgroup/cgroup.controllers; then
  V=2; CG=/sys/fs/cgroup/$CG_NAME; mkdir "$CG" || exit 2
  echo +memory > /sys/fs/cgroup/cgroup.subtree_control 2>/dev/null
  echo "$LIMIT" > "$CG/memory.max"; echo 0 > "$CG/memory.swap.max" 2>/dev/null
  oom_count() { awk '$1=="oom_kill"{print $2}' "$CG/memory.events"; }
else
  V=1; CG=/sys/fs/cgroup/memory/$CG_NAME; mkdir "$CG" || exit 2
  echo "$LIMIT" > "$CG/memory.limit_in_bytes"
  echo "$LIMIT" > "$CG/memory.memsw.limit_in_bytes" 2>/dev/null
  oom_count() { awk '$1=="oom_kill"{print $2}' "$CG/memory.oom_control"; }
fi
kill_all() {
  [ -w "$CG/cgroup.kill" ] && echo 1 > "$CG/cgroup.kill"
  local i p
  for i in 1 2 3 4 5; do
    for p in $(cat "$CG/cgroup.procs" 2>/dev/null); do kill -9 "$p" 2>/dev/null; done
    [ -z "$(cat "$CG/cgroup.procs" 2>/dev/null)" ] && break
    sleep 0.1
  done
}
trap 'kill_all; sleep 0.2; rmdir "$CG" 2>/dev/null' EXIT
trap 'exit 130' INT TERM

mkdir -p "$RESULTS"; : > "$RESULTS/runs.jsonl"
{ echo "kernel=$(uname -r)"; echo "cgroup_v=$V"; echo "limit_mb=$LIMIT_MB"; echo "runs_per_case=$N"
  echo "mprof=$(pip show memory_profiler 2>/dev/null | awk '/^Version/{print $2}')"
  echo "command=mprof run --multiprocess -E"; } > "$RESULTS/meta.txt"
echo "mprof under cgroup v$V limit ${LIMIT_MB}MB, $N runs per case"
for c in $CASES; do
  printf '%-8s ' "$c"
  for i in $(seq 1 "$N"); do
    d=$RESULTS/$c-$i; mkdir -p "$d"; kill_all
    before=$(oom_count)
    { (
      cd "$d" || exit 99
      echo $BASHPID > "$CG/cgroup.procs" || exit 98
      exec timeout -s KILL 60 mprof run --multiprocess -E -o run.dat "$BIN/wk_$c"
    ) >"$d/mprof.out" 2>&1; } 2>/dev/null
    rc=$?
    sleep 0.15
    after=$(oom_count); kill_all
    mprof peak "$d/run.dat" > "$d/peak.txt" 2>&1
    printf '{"case":"%s","run":%d,"rc":%d,"oom_delta":%d}\n' "$c" "$i" "$rc" "$((after - before))" >> "$RESULTS/runs.jsonl"
    printf '.'
  done
  echo
done
python3 -I "$HERE/mprof_summary.py" "$RESULTS" | tee "$RESULTS/table.txt"
