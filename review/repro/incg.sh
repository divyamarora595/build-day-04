#!/bin/bash
# usage: incg.sh LIMIT_MB cmd...   runs cmd inside fresh v1 memory cgroup
L=$1; shift
CG=/sys/fs/cgroup/memory/rv-$$
mkdir $CG; echo $((L<<20)) > $CG/memory.limit_in_bytes; echo $((L<<20)) > $CG/memory.memsw.limit_in_bytes 2>/dev/null
echo $$ > $CG/cgroup.procs
"$@"; rc=$?
echo $$ > /sys/fs/cgroup/memory/cgroup.procs
for p in $(cat $CG/cgroup.procs); do kill -9 $p; done; sleep .2; rmdir $CG
exit $rc
