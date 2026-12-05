#!/usr/bin/env python3
"""分析 drag-step-probe.py 的手動拖曳記錄：Jetson 指標落後 Windows 游標多少。

用法：drag-burst-analyze.py <label>
不依賴座標換算是否準確，用兩種與比例無關的方法：
  burst  把游標軌跡切成「連續移動的一段」（中間停頓 < 0.4 秒），比較每段開始與結束的時間：
         start = Jetson 指標開始動 − 游標開始動；end = Jetson 指標停止 − 游標停止。
         有排隊時 end 會遠大於 start，且隨段落長度增加。
  corr   每 2 秒一個視窗，找讓游標與 Jetson 指標軌跡相關係數最大的時間位移。
另外輸出 Jetson 指標每秒的位置更新數（合併生效時會低於游標事件率）。
"""
import json
import os
import statistics as st
import sys

import numpy as np

label = sys.argv[1]
logs = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "logs")
d = json.load(open(os.path.join(logs, "dragstep-%s.json" % label)))
cur = [(t, x) for t, x in d["cursor"]]
Q = []
for line in open(os.path.join(logs, "dragstep-%s.log" % label)):
    f = line.split()
    if f[0] == "Q":
        Q.append((float(f[1]), float(f[2]), int(f[3])))
GAP = 0.4


def bursts(seq):
    out, s = [], 0
    for i in range(1, len(seq) + 1):
        if i == len(seq) or seq[i][0] - seq[i - 1][0] > GAP:
            if i - s >= 20 and seq[i - 1][0] - seq[s][0] >= 1.0:
                out.append((seq[s][0], seq[i - 1][0], i - s))
            s = i
    return out


cb, qb = bursts(cur), bursts(Q)
print("label=%s cursor changes=%d, Jetson pointer changes=%d" % (label, len(cur), len(Q)))
print("bursts: cursor=%d jetson=%d" % (len(cb), len(qb)))
rows = []
for t0, t1, n in cb:
    # 對應的 Jetson 段：開始時間最接近且不早於游標開始前 0.1 秒
    cand = [b for b in qb if t0 - 0.1 <= b[0] <= t0 + 2.0]
    if not cand:
        continue
    q = cand[0]
    held = sum(1 for e in Q if q[0] <= e[0] <= q[1] and e[2] & 0x100) / max(1, q[2])
    rows.append((t1 - t0, n / (t1 - t0), q[2] / max(1e-3, q[1] - q[0]), (q[0] - t0) * 1000, (q[1] - t1) * 1000, held))
    print("burst %.1fs: cursor %.0f/s, jetson %.0f/s, start lag %.0f ms, end lag %.0f ms, button held %.0f%%" % (
        rows[-1][0], rows[-1][1], rows[-1][2], rows[-1][3], rows[-1][4], held * 100))
for i, name in [(3, "start lag"), (4, "end lag")]:
    v = sorted(r[i] for r in rows)
    if v:
        print("%s: n=%d median=%.0f min=%.0f max=%.0f ms" % (name, len(v), st.median(v), v[0], v[-1]))

STEP = 0.005
t0 = min(cur[0][0], Q[0][0])
t1 = max(cur[-1][0], Q[-1][0])
grid = np.arange(t0, t1, STEP)


def hold(seq):
    ts = np.array([s[0] for s in seq])
    xs = np.array([s[1] for s in seq])
    return xs[np.clip(np.searchsorted(ts, grid, side="right") - 1, 0, len(xs) - 1)]


a, b = hold(cur), hold(Q)
WIN, HOP, MAXLAG = int(2 / STEP), int(0.5 / STEP), int(3 / STEP)
lags = []
for s in range(0, len(grid) - WIN - MAXLAG, HOP):
    aa = a[s:s + WIN]
    if aa.max() - aa.min() < 150:
        continue
    best = None
    for k in range(0, MAXLAG, 2):
        bb = b[s + k:s + k + WIN]
        if bb.std() < 1:
            continue
        c = np.corrcoef(aa, bb)[0, 1]
        if best is None or c > best[0]:
            best = (c, k)
    if best and best[0] > 0.9:
        lags.append(best[1] * STEP * 1000)
if lags:
    lags.sort()
    print("corr lag: windows=%d median=%.0f p90=%.0f max=%.0f ms (search limit %.0f ms)" % (
        len(lags), st.median(lags), lags[int(len(lags) * 0.9)], lags[-1], MAXLAG * STEP * 1000))
else:
    print("corr lag: no usable windows")
