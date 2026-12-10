#!/bin/bash
# Full suite. Needs root, a memory cgroup, python3, cargo, and pip's memory_profiler.
#   WHYKILLED=/path/to/whykilled tests/run_all.sh [N]     (N default 20)
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
N=${1:-20}
rc=0
echo "== 1. bare cgroup kills (checks the demo cases themselves) =="
WHYKILLED=bare "$HERE/run_kills.sh" "$N" || rc=1
echo; echo "== 2. whykilled on every case =="
"$HERE/run_kills.sh" "$N" || rc=1
echo; echo "== 3. mprof run --multiprocess on the same cases =="
"$HERE/run_mprof.sh" "$N" || rc=1
echo; echo "== 4. overhead: bare vs whykilled vs mprof =="
python3 "$HERE/overhead.py" 10 || rc=1
exit $rc
