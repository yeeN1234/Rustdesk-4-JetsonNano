#!/usr/bin/env python3
"""合併 latency-probe.py 的輸出與 latency-target.py 的記錄，算出各段延遲。

用法：latency-analyze.py <probe.json> <target.log>
"""
import bisect
import json
import statistics as st
import sys

BITS = 10
MOD = 1 << BITS


def ungray(g):
    b = 0
    while g:
        b ^= g
        g >>= 1
    return b


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(len(v) * p))]


def summary(name, v):
    if not v:
        print("%s: no samples" % name)
        return
    print("%s: n=%d median=%.0f p10=%.0f p90=%.0f min=%.0f max=%.0f ms" % (
        name, len(v), st.median(v), pct(v, 0.1), pct(v, 0.9), min(v), max(v)))


probe = json.load(open(sys.argv[1]))
frames, clicks = [], []
for line in open(sys.argv[2]):
    f = line.split()
    if f[0] == "F":
        frames.append(float(f[2]))
    elif f[0] == "C":
        clicks.append((float(f[2]), float(f[3])))

off = (probe["sync_before"]["offset_s"] + probe["sync_after"]["offset_s"]) / 2
print("clock offset before/after = %.4f / %.4f s, rtt %.2f / %.2f ms, sample period %.2f ms" % (
    probe["sync_before"]["offset_s"], probe["sync_after"]["offset_s"],
    probe["sync_before"]["rtt_ms"], probe["sync_after"]["rtt_ms"], probe["sample_period_ms"]))

video, prev_code, shown = [], None, 0
flips = []
prev_pad = None
for t, code, pad in probe["events"]:
    tj = t + off
    if prev_pad is not None and pad != prev_pad:
        flips.append(tj)
    prev_pad = pad
    if code == prev_code:
        continue
    first = prev_code is None
    prev_code = code
    if first:
        continue
    nmax = bisect.bisect_right(frames, tj)  # 已繪製的最大幀號
    if nmax == 0:
        continue
    n = nmax - ((nmax - ungray(code)) % MOD)
    if n < 1:
        continue
    shown += 1
    video.append((tj - frames[n - 1]) * 1000)

print("displayed updates: %d in %.1f s = %.1f /s" % (shown, probe["duration_s"], shown / probe["duration_s"]))
summary("video path (drawn on Jetson -> visible on Windows)", video)

wclicks = [t + off for t in probe["clicks"]]
inp, loc, vid, tot = [], [], [], []
for t1, t2 in clicks:
    i = bisect.bisect_right(wclicks, t1 + 0.005) - 1
    if i < 0 or t1 - wclicks[i] > 2.0:
        continue
    t0 = wclicks[i]
    j = bisect.bisect_left(flips, t0)
    if j >= len(flips) or flips[j] - t0 > 3.0:
        continue
    t3 = flips[j]
    inp.append((t1 - t0) * 1000)
    loc.append((t2 - t1) * 1000)
    vid.append((t3 - t2) * 1000)
    tot.append((t3 - t0) * 1000)
    print("click: input %.0f | app draw %.1f | back to screen %.0f | total %.0f ms" % (
        inp[-1], loc[-1], vid[-1], tot[-1]))
summary("click input path (Windows click -> Jetson app gets event)", inp)
summary("click app draw (event -> drawn)", loc)
summary("click return path (drawn -> visible on Windows)", vid)
summary("click total (Windows click -> visible on Windows)", tot)
