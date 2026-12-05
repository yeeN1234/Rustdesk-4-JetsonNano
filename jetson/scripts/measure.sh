#!/bin/bash
# measure.sh <標籤> [秒數]：在 Jetson 桌面跑 60 Hz 的動態負載，同時取樣負責這條連線的 RustDesk 程序
# （系統服務的 --server，或直接執行的測試程式主程序）。客戶端要先連上、選好編碼格式。
# 結果寫在腳本旁的 m-<標籤>-<時間>.jsonl，最後印出平均。需要 tegrastats（L4T 內建）。
# DISPLAY、XAUTHORITY 沿用環境變數，沒設定時用 :1 與 GDM 的預設位置。
set -eu
label=${1:?標籤}
secs=${2:-60}
here=$(dirname "$(realpath "$0")")
export DISPLAY=${DISPLAY:-:1}
export XAUTHORITY=${XAUTHORITY:-/run/user/$(id -u)/gdm/Xauthority}

pid=$(ps -eo pid,args | awk '$2 ~ /rustdesk$/ && $3 == "--server" {print $1; exit}')
if [ -z "$pid" ]; then
    # 沒有安裝成服務時，由不帶參數的主程序負責連線
    pid=$(ps -eo pid,args | awk '$2 ~ /rustdesk$/ && NF == 2 {print $1; exit}')
fi
[ -n "$pid" ] || { echo "找不到 RustDesk 的 --server 或主程序" >&2; exit 1; }

out="$here/m-$label-$(date +%H%M%S).jsonl"
echo "label=$label pid=$pid args=$(tr '\0' ' ' </proc/"$pid"/cmdline) mode=$(xrandr | awk '/\*/{print $1; exit}')"
python3 "$here/desktop-workload.py" --seconds "$secs" --hz 60 > "$out.workload" 2>&1 &
w=$!
sleep 3
python3 "$here/sample-server.py" "$pid" $((secs - 8)) > "$out"
wait $w
python3 - "$out" <<'PY'
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
avg = lambda xs: sum(xs) / len(xs)
print("samples=%d server_cpu_one_core_pct avg=%.1f max=%.1f | host_busy_pct avg=%.1f | server_rss_mib=%.0f" % (
    len(rows), avg([r["server_cpu_one_core_pct"] for r in rows]),
    max(r["server_cpu_one_core_pct"] for r in rows),
    avg([r["host_busy_pct"] for r in rows]), avg([r["server_rss_kib"] for r in rows]) / 1024))
PY
tail -2 "$out.workload"
