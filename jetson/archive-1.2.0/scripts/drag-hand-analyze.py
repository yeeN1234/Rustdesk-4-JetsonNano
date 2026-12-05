#!/usr/bin/env python3
"""分析 drag-step-probe.py 錄到的手動拖曳：估計各段軌跡之間的時間差。

用法：drag-hand-analyze.py <label>
軌跡：cursor（Windows 游標）、Q（Jetson 指標）、W（視窗管理員回報的視窗位置）、seen（Windows 上看到的視窗）。
每 2 秒一個視窗（每次前進 0.5 秒），只取有明顯移動的視窗，找出讓兩條軌跡最吻合的時間位移
（以差值的標準差最小為準，所以固定的位置偏移不影響）。
"""
import json
import os
import statistics as st
import sys

import numpy as np

label = sys.argv[1]
logs = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "logs")
d = json.load(open(os.path.join(logs, "dragstep-%s.json" % label)))
Q, W = [], []
for line in open(os.path.join(logs, "dragstep-%s.log" % label)):
    f = line.split()
    if f[0] == "Q":
        Q.append((float(f[1]), float(f[2])))
    elif f[0] == "W":
        W.append((float(f[1]), float(f[2])))
tr = {"cursor": d["cursor"], "Q": Q, "W": W, "seen": d["seen"]}
t0 = min(v[0][0] for v in tr.values() if v)
t1 = max(v[-1][0] for v in tr.values() if v)
STEP = 0.005
grid = np.arange(t0, t1, STEP)


def hold(seq):
    # 階梯取樣：每個時刻取最近一次已知的位置
    ts = np.array([s[0] for s in seq])
    xs = np.array([s[1] for s in seq])
    idx = np.clip(np.searchsorted(ts, grid, side="right") - 1, 0, len(xs) - 1)
    return xs[idx]


sig = {k: hold(v) for k, v in tr.items() if v}
WIN, HOP, MAXLAG = int(2 / STEP), int(0.5 / STEP), int(2.0 / STEP)


def lag(a, b):
    out = []
    for s in range(MAXLAG, len(grid) - WIN, HOP):
        bb = b[s:s + WIN]
        if bb.max() - bb.min() < 150:
            continue
        best = None
        for k in range(0, MAXLAG, 2):
            e = np.std(a[s - k:s - k + WIN] - bb)
            if best is None or e < best[0]:
                best = (e, k)
        if best[0] < 60:
            out.append(best[1] * STEP * 1000)
    return out


print("label=%s duration=%.1fs events: cursor=%d Q=%d W=%d seen=%d" % (
    label, t1 - t0, len(tr["cursor"]), len(Q), len(W), len(tr["seen"])))
for a, b, name in [("cursor", "Q", "input: Windows cursor -> Jetson pointer"),
                   ("Q", "W", "wm: Jetson pointer -> window position"),
                   ("W", "seen", "back: window position -> seen on Windows"),
                   ("cursor", "seen", "total: Windows cursor -> seen on Windows")]:
    v = sorted(lag(sig[a], sig[b]))
    if v:
        print("%s: windows=%d median=%.0f p10=%.0f p90=%.0f max=%.0f ms" % (
            name, len(v), st.median(v), v[int(len(v) * 0.1)], v[int(len(v) * 0.9)], v[-1]))
    else:
        print("%s: no usable windows" % name)
