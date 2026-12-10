for i in $(seq 1 30); do /tmp/rv/worker /tmp/rv/w.py; done
exec /tmp/rv/grower /tmp/rv/g.py
