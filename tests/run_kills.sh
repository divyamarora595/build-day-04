#!/bin/bash
# Run each kill case N times inside a memory cgroup and check whykilled's report.
#
#   tests/run_kills.sh [N]            default N=20
#
# Environment:
#   WHYKILLED   binary to test (default target/release/whykilled).
#               Set WHYKILLED=bare to run the cases with no tool at all; this
#               only checks that the kernel really kills them (oom_kill rises).
#   CASES       space separated case names (default: all)
#   LIMIT_MB    memory limit of the cgroup (default 200)
#   RESULTS     output directory (default tests/results/kills-<utc time>[-bare])
#   TIMEOUT     seconds per run before it is killed (default 60)
#
# Needs root and a memory cgroup (v1 or v2). Writes runs.jsonl, per-run reports
# and table.txt into the results directory. Exit code 0 only if every case
# meets the pass bar in tests/summarize.py.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(dirname "$HERE")
N=${1:-20}
WK=${WHYKILLED:-$ROOT/target/release/whykilled}
CASES=${CASES:-"slow fast slow2 fast2 burst split8 survive sigkill exit137"}
LIMIT_MB=${LIMIT_MB:-200}
TIMEOUT=${TIMEOUT:-60}
LIMIT=$((LIMIT_MB * 1024 * 1024))
TAG=$(date -u +%Y%m%dT%H%M%SZ)
[ "$WK" = bare ] && TAG=$TAG-bare
RESULTS=${RESULTS:-$HERE/results/kills-$TAG}
CG_NAME=whykilled-test-$$

[ "$(id -u)" = 0 ] || { echo "run as root (cgroup writes)" >&2; exit 2; }
if [ "$WK" != bare ] && [ ! -x "$WK" ]; then
  echo "whykilled binary not found: $WK (set WHYKILLED=path, or WHYKILLED=bare)" >&2; exit 2
fi
"$ROOT/demo/build.sh" >/dev/null 2>&1 || { echo "demo build failed" >&2; exit 2; }
BIN=$ROOT/demo/bin

# --- cgroup flavour ---------------------------------------------------------
if [ -f /sys/fs/cgroup/cgroup.controllers ] && grep -qw memory /sys/fs/cgroup/cgroup.controllers; then
  V=2; CG=/sys/fs/cgroup/$CG_NAME
  mkdir "$CG" || exit 2
  echo +memory > /sys/fs/cgroup/cgroup.subtree_control 2>/dev/null
  echo "$LIMIT" > "$CG/memory.max"
  echo 0 > "$CG/memory.swap.max" 2>/dev/null
  oom_count() { awk '$1=="oom_kill"{print $2}' "$CG/memory.events"; }
elif [ -d /sys/fs/cgroup/memory ]; then
  V=1; CG=/sys/fs/cgroup/memory/$CG_NAME
  mkdir "$CG" || exit 2
  echo "$LIMIT" > "$CG/memory.limit_in_bytes"
  # no swap: keep memsw equal to the limit when the file exists
  echo "$LIMIT" > "$CG/memory.memsw.limit_in_bytes" 2>/dev/null
  oom_count() { awk '$1=="oom_kill"{print $2}' "$CG/memory.oom_control"; }
else
  echo "no memory cgroup found" >&2; exit 2
fi

kill_all() {
  if [ -w "$CG/cgroup.kill" ]; then echo 1 > "$CG/cgroup.kill"; fi
  local i p
  for i in 1 2 3 4 5; do
    for p in $(cat "$CG/cgroup.procs" 2>/dev/null); do kill -9 "$p" 2>/dev/null; done
    [ -z "$(cat "$CG/cgroup.procs" 2>/dev/null)" ] && break
    sleep 0.1
  done
}
cleanup() { kill_all; sleep 0.2; rmdir "$CG" 2>/dev/null || echo "warning: could not remove $CG" >&2; }
trap cleanup EXIT
trap 'exit 130' INT TERM

mkdir -p "$RESULTS"
: > "$RESULTS/runs.jsonl"
{
  echo "date_utc=$TAG"; echo "kernel=$(uname -r)"; echo "cgroup_v=$V"; echo "limit_mb=$LIMIT_MB"
  echo "runs_per_case=$N"; echo "whykilled=$WK"; echo "cases=$CASES"
  [ "$WK" != bare ] && echo "whykilled_version=$("$WK" --version 2>&1 | head -1)"
} > "$RESULTS/meta.txt"
echo "cgroup v$V $CG limit ${LIMIT_MB}MB, $N runs per case, tool: $WK"

for c in $CASES; do
  [ -x "$BIN/wk_$c" ] || { echo "unknown case $c" >&2; continue; }
  printf '%-8s ' "$c"
  for i in $(seq 1 "$N"); do
    d=$RESULTS/$c-$i; mkdir -p "$d"
    kill_all
    before=$(oom_count)
    { (
      cd "$d" || exit 99
      echo $BASHPID > "$CG/cgroup.procs" || exit 98
      if [ "$WK" = bare ]; then
        exec timeout -s KILL "$TIMEOUT" "$BIN/wk_$c"
      else
        exec timeout -s KILL "$TIMEOUT" "$WK" "$BIN/wk_$c"
      fi
    ) >"$d/stdout.txt" 2>"$d/stderr.txt"; } 2>/dev/null
    rc=$?
    sleep 0.15
    after=$(oom_count)
    kill_all
    printf '{"case":"%s","run":%d,"rc":%d,"oom_delta":%d}\n' "$c" "$i" "$rc" "$((after - before))" \
      >> "$RESULTS/runs.jsonl"
    printf '.'
  done
  echo
done

python3 -I "$HERE/summarize.py" "$RESULTS" "$LIMIT_MB" | tee "$RESULTS/table.txt"
exit "${PIPESTATUS[0]}"
