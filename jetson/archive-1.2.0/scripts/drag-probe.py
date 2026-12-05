#!/usr/bin/env python3
"""Windows 端拖曳追蹤探針：在 RustDesk 視窗內的一條橫列上追蹤洋紅色視窗的中心 x。

用法：drag-probe.py --out probe.json --log <拉回來的 drag-test 記錄路徑> --remote-log <Jetson 上的記錄路徑>
座標換算沿用 latency-probe 量到的幾何：螢幕 x=168 對應遠端 x=64，比例 99.8/120。
只讀螢幕，不注入輸入。
"""
import argparse
import bisect
import importlib.util
import json
import os
import statistics as st
import subprocess
import time

import numpy as np

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("lp", os.path.join(here, "latency-probe.py"))
lp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lp)

ap = argparse.ArgumentParser()
ap.add_argument("--seconds", type=float, default=24)
ap.add_argument("--host", required=True)
ap.add_argument("--dir", default="rustdesk-test")
ap.add_argument("--label", required=True)
ap.add_argument("--speed", type=float, default=400)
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
rlog = "%s/drag-%s.log" % (args.dir, args.label)
s0 = lp.sync(args.host, args.dir + "/timeecho.py")
drag = subprocess.Popen(
    ["ssh", "-o", "BatchMode=yes", args.host,
     "DISPLAY=:0 python3 %s/drag-test.py --seconds %g --speed %g --log %s" % (
         args.dir, args.seconds - 6, args.speed, rlog)])

sy = int(round(args.sy0 + (args.remote_y - args.ry0) * args.scale))
g = lp.Grab(args.x_min, sy, args.x_max - args.x_min, 3)
obs = []
start = lp.clk()
while lp.clk() - start < args.seconds:
    ta = lp.clk()
    img = g.grab()[1].astype(np.int16)
    tb = lp.clk()
    m = (img[:, 2] > 190) & (img[:, 0] > 190) & (img[:, 1] < 90)
    xs = np.nonzero(m)[0]
    if len(xs) > 150:
        sx = float(np.median(xs)) + args.x_min
        obs.append(((ta + tb) / 2, (sx - args.sx0) / args.scale + args.rx0, int(len(xs))))
drag.wait()
s1 = lp.sync(args.host, args.dir + "/timeecho.py")
off = (s0["offset_s"] + s1["offset_s"]) / 2
local = os.path.join(logs, "drag-%s.log" % args.label)
subprocess.check_call(["scp", "-q", "-o", "BatchMode=yes", "%s:%s" % (args.host, rlog), local])

P, W = [], []
for line in open(local):
    f = line.split()
    if f[0] == "P":
        P.append((float(f[1]), float(f[2])))
    elif f[0] == "W":
        W.append((float(f[1]), float(f[2])))
pt = [p[0] for p in P]


def pointer(t):
    i = bisect.bisect_right(pt, t)
    if i <= 0 or i >= len(P):
        return None
    (t0, x0), (t1, x1) = P[i - 1], P[i]
    return x0 + (x1 - x0) * (t - t0) / (t1 - t0) if t1 > t0 else x0


def lags(samples):
    out = []
    for t, x in samples:
        a, b, c = pointer(t - 0.6), pointer(t), pointer(t + 0.1)
        if a is None or b is None or c is None:
            continue
        v = (b - a) / 0.6
        # 只取前 0.6 秒到後 0.1 秒都維持等速同方向的時段，避開折返點
        if abs(abs(v) - args.speed) > args.speed * 0.08 or (c - b) * v <= 0:
            continue
        out.append((b - x) / v * 1000)
    return out


def show(name, v):
    if not v:
        print("%s: no samples" % name)
        return None
    v = sorted(v)
    r = {"n": len(v), "median": st.median(v), "p10": v[int(len(v) * 0.1)],
         "p90": v[int(len(v) * 0.9)], "max": v[-1]}
    print("%s: n=%d median=%.0f p10=%.0f p90=%.0f max=%.0f ms" % (
        name, r["n"], r["median"], r["p10"], r["p90"], r["max"]))
    return r


# 只在觀察到的 x 有變化時取樣，避免把「同一張畫面被重複看到」算成更大的延遲
seen, last = [], None
for t, x, n in obs:
    if last is None or abs(x - last) > 1.5:
        seen.append((t + off, x))
        last = x
dur = (P[-1][0] - P[0][0]) if P else 0
print("label=%s sync rtt %.1f/%.1f ms, pointer steps=%d in %.1fs, probe samples=%d, distinct positions seen=%d (%.1f/s)" % (
    args.label, s0["rtt_ms"], s1["rtt_ms"], len(P), dur, len(obs), len(seen), len(seen) / dur if dur else 0))
r1 = show("window manager lag (pointer -> X-reported window position)", lags(W))
r2 = show("total lag (pointer -> window seen on Windows)", lags(seen))
json.dump({"sync": [s0, s1], "obs": obs, "wm": r1, "total": r2},
          open(os.path.join(logs, "drag-%s.json" % args.label), "w"))
