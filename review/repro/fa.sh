# unrelated grower in same cgroup, started separately
( sleep 0.5; /tmp/rv/grower /tmp/rv/g.py ) &
/tmp/wk-review/target/release/whykilled sh -c 'sleep 3; kill -9 $$'
echo rc=$?
wait
