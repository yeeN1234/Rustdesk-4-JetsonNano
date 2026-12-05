#!/bin/bash
# measure.sh <label> [seconds]: run the fixed 30 Hz desktop workload while sampling
# the live rustdesk --server process. Needs an established client session.
set -eu
label=${1:?label}; secs=${2:-60}
here=$(dirname "$(realpath "$0")")
export DISPLAY=:0 XAUTHORITY=$HOME/.Xauthority
pid=$(pgrep -f "rustdesk +--server" | head -1)
out="$here/measure-$label-$(date +%H%M%S).jsonl"
echo "label=$label server_pid=$pid exe=$(ps -o args= -p "$pid") mode=$(xrandr | grep '\*' | awk '{print $1}')"
python3 "$here/desktop-workload.py" --seconds "$secs" --hz 60 &
w=$!
sleep 3
python3 "$here/sample-server.py" "$pid" $((secs - 8)) > "$out"
wait $w
python3 - "$out" <<'PY'
import json, re, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
avg = lambda xs: sum(xs) / len(xs)
ram = [int(re.search(r"RAM (\d+)/", r["tegrastats"]).group(1)) for r in rows]
print("samples=%d server_cpu_one_core_pct avg=%.1f max=%.1f | host_busy_pct avg=%.1f | server_rss_mib=%.0f | host_ram_used_mib=%.0f" % (
    len(rows), avg([r["server_cpu_one_core_pct"] for r in rows]), max(r["server_cpu_one_core_pct"] for r in rows),
    avg([r["host_busy_pct"] for r in rows]), avg([r["server_rss_kib"] for r in rows]) / 1024, avg(ram)))
PY
echo "raw=$out"
