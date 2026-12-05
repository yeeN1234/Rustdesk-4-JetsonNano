#!/usr/bin/env python3
"""從 Windows 端經 RustDesk 拖曳 Jetson 視窗時的逐步延遲。

Jetson 端 drag-test.py --idle 記錄指標（Q）與視窗位置（W）的變化；本程式記錄 Windows
游標位置的變化與 RustDesk 視窗內洋紅視窗被看到的位置。拖曳本身由外部（真實滑鼠輸入）
以「跳一步、停一下」的方式進行，本程式不注入輸入。每一步拆成：
  input  Windows 游標移動 → Jetson 指標移動
  wm     Jetson 指標移動 → 視窗管理員把視窗移到定位
  back   視窗到定位 → Windows 上看到視窗到定位
"""
import argparse
import ctypes
import importlib.util
import json
import os
import statistics as st
import subprocess
from ctypes import wintypes

import numpy as np

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("lp", os.path.join(here, "latency-probe.py"))
lp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lp)

ap = argparse.ArgumentParser()
ap.add_argument("--seconds", type=float, default=45)
ap.add_argument("--host", required=True)
ap.add_argument("--dir", default="rustdesk-test")
ap.add_argument("--label", required=True)
ap.add_argument("--scale", type=float, default=99.8 / 120)
ap.add_argument("--sx0", type=float, default=168)
ap.add_argument("--rx0", type=float, default=64)
ap.add_argument("--sy0", type=float, default=419)
ap.add_argument("--ry0", type=float, default=360)
ap.add_argument("--remote-y", type=float, default=600)
ap.add_argument("--x-min", type=int, default=116)
ap.add_argument("--x-max", type=int, default=1370)
args = ap.parse_args()

logs = os.path.join(here, "..", "logs")
rlog = "%s/dragstep-%s.log" % (args.dir, args.label)
s0 = lp.sync(args.host, args.dir + "/timeecho.py")
remote = subprocess.Popen(
    ["ssh", "-o", "BatchMode=yes", args.host,
     "DISPLAY=:0 python3 %s/drag-test.py --idle --seconds %g --log %s" % (args.dir, args.seconds + 3, rlog)])

sy = int(round(args.sy0 + (args.remote_y - args.ry0) * args.scale))
g = lp.Grab(args.x_min, sy, args.x_max - args.x_min, 3)
pt = wintypes.POINT()
cur, seen = [], []
lc = ls = None
start = lp.clk()
while lp.clk() - start < args.seconds:
    lp.user32.GetCursorPos(ctypes.byref(pt))
    t = lp.clk()
    if pt.x != lc:
        lc = pt.x
        cur.append((t, (lc - args.sx0) / args.scale + args.rx0))
    ta = lp.clk()
    img = g.grab()[1].astype(np.int16)
    tb = lp.clk()
    xs = np.nonzero((img[:, 2] > 190) & (img[:, 0] > 190) & (img[:, 1] < 90))[0]
    if len(xs) > 150:
        x = (float(np.median(xs)) + args.x_min - args.sx0) / args.scale + args.rx0
        if ls is None or abs(x - ls) > 1.5:
            ls = x
            seen.append(((ta + tb) / 2, x))
remote.wait()
s1 = lp.sync(args.host, args.dir + "/timeecho.py")
off = (s0["offset_s"] + s1["offset_s"]) / 2
local = os.path.join(logs, "dragstep-%s.log" % args.label)
subprocess.check_call(["scp", "-q", "-o", "BatchMode=yes", "%s:%s" % (args.host, rlog), local])
cur = [(t + off, x) for t, x in cur]
seen = [(t + off, x) for t, x in seen]
Q, W = [], []
for line in open(local):
    f = line.split()
    if f[0] == "Q":
        Q.append((float(f[1]), float(f[2]), int(f[3])))
    elif f[0] == "W":
        W.append((float(f[1]), float(f[2])))
json.dump({"sync": [s0, s1], "cursor": cur, "seen": seen}, open(os.path.join(logs, "dragstep-%s.json" % args.label), "w"))


def first_after(seq, t):
    for s in seq:
        if s[0] >= t:
            return s
    return None


def settle(seq, t0, t1):
    """t0..t1 之間最後一次變化的時間與值。"""
    last = None
    for s in seq:
        if t0 <= s[0] < t1:
            last = s
    return last


# 一步＝游標在靜止至少 0.8 秒後開始移動；只取 Jetson 回報左鍵按住（mask bit 8）的步
steps = [cur[i][0] for i in range(1, len(cur)) if cur[i][0] - cur[i - 1][0] > 0.8]
rows = []
for k, t0 in enumerate(steps):
    t_end = steps[k + 1] if k + 1 < len(steps) else t0 + 1.5
    t_end = min(t_end, t0 + 1.5)
    q = first_after(Q, t0 - 0.005)
    if not q or q[0] > t_end or not (q[2] & 0x100):
        continue
    w = settle(W, t0, t_end)
    s = settle(seen, t0, t_end)
    if not w or not s or abs(s[1] - w[1]) > 12:
        continue
    rows.append(((q[0] - t0) * 1000, (w[0] - q[0]) * 1000, (s[0] - w[0]) * 1000, (s[0] - t0) * 1000))
    print("step: input %.0f | wm %.0f | back %.0f | total %.0f ms" % rows[-1])
print("label=%s steps detected=%d usable=%d, sync rtt %.1f/%.1f ms" % (
    args.label, len(steps), len(rows), s0["rtt_ms"], s1["rtt_ms"]))
for i, name in enumerate(["input (Windows cursor -> Jetson pointer)", "wm (pointer -> window in place)",
                          "back (window in place -> seen on Windows)", "total"]):
    v = sorted(r[i] for r in rows)
    if v:
        print("%s: n=%d median=%.0f min=%.0f max=%.0f ms" % (name, len(v), st.median(v), v[0], v[-1]))
