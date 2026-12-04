#!/bin/bash
# 用法：latency-start.sh [x] [y] [seconds]
# 重新啟動 Jetson 桌面上的延遲測試畫面，並在執行期間避免 xscreensaver 讓桌面變黑。
set -u
dir="$HOME/rustdesk-test"
export DISPLAY=:0
for p in $(pgrep -u "$(id -u)" -x python3); do
    grep -qa latency-target.py "/proc/$p/cmdline" 2>/dev/null && kill "$p"
done
sleep 1
xscreensaver-command -deactivate >/dev/null 2>&1
nohup python3 "$dir/latency-target.py" --seconds "${3:-1200}" --x "${1:-4}" --y "${2:-300}" \
    --log "$dir/latency-target.log" >/dev/null 2>"$dir/latency-target.err" &
t=$!
nohup bash -c "while kill -0 $t 2>/dev/null; do xscreensaver-command -deactivate >/dev/null 2>&1; sleep 20; done" >/dev/null 2>&1 &
sleep 3
tail -n 1 "$dir/latency-target.log"
cat "$dir/latency-target.err"
