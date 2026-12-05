#!/usr/bin/env python3
"""Windows 端延遲探針。

在螢幕上找出 RustDesk 視窗裡 latency-target.py 的洋紅／青色定位塊，之後高速擷取
那一小塊區域，記錄：位元計數每次變化的時間、點擊板顏色翻轉的時間、滑鼠左鍵按下的時間。
開始與結束各量一次與 Jetson 的時鐘偏移（經 ssh 往返，取最小 RTT 的樣本）。
只讀螢幕與滑鼠狀態，不注入任何輸入。
"""
import argparse
import ctypes
import json
import subprocess
import threading
import time
from ctypes import wintypes

import numpy as np

BITS = 10
ctypes.windll.shcore.SetProcessDpiAwareness(2)
user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32
ctypes.windll.winmm.timeBeginPeriod(1)

V = ctypes.c_void_p
user32.GetDC.restype = V
user32.GetDC.argtypes = [V]
gdi32.CreateCompatibleDC.restype = V
gdi32.CreateCompatibleDC.argtypes = [V]
gdi32.CreateCompatibleBitmap.restype = V
gdi32.CreateCompatibleBitmap.argtypes = [V, ctypes.c_int, ctypes.c_int]
gdi32.SelectObject.restype = V
gdi32.SelectObject.argtypes = [V, V]
gdi32.BitBlt.argtypes = [V] + [ctypes.c_int] * 4 + [V, ctypes.c_int, ctypes.c_int, wintypes.DWORD]
gdi32.GetDIBits.argtypes = [V, V, wintypes.UINT, wintypes.UINT, V, V, wintypes.UINT]

_b = time.time()
_p = time.perf_counter()


def clk():
    return _b + (time.perf_counter() - _p)


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ("biSize", wintypes.DWORD), ("biWidth", ctypes.c_long), ("biHeight", ctypes.c_long),
        ("biPlanes", wintypes.WORD), ("biBitCount", wintypes.WORD), ("biCompression", wintypes.DWORD),
        ("biSizeImage", wintypes.DWORD), ("biXPelsPerMeter", ctypes.c_long),
        ("biYPelsPerMeter", ctypes.c_long), ("biClrUsed", wintypes.DWORD),
        ("biClrImportant", wintypes.DWORD),
    ]


class Grab:
    def __init__(self, x, y, w, h):
        self.x, self.y, self.w, self.h = x, y, w, h
        self.sdc = user32.GetDC(None)
        self.mdc = gdi32.CreateCompatibleDC(self.sdc)
        self.bmp = gdi32.CreateCompatibleBitmap(self.sdc, w, h)
        gdi32.SelectObject(self.mdc, self.bmp)
        self.bmi = BITMAPINFOHEADER(40, w, -h, 1, 32, 0, 0, 0, 0, 0, 0)
        self.buf = ctypes.create_string_buffer(w * h * 4)

    def grab(self):
        gdi32.BitBlt(self.mdc, 0, 0, self.w, self.h, self.sdc, self.x, self.y, 0x00CC0020)
        gdi32.GetDIBits(self.mdc, self.bmp, 0, self.h, self.buf, ctypes.byref(self.bmi), 0)
        return np.frombuffer(self.buf, np.uint8).reshape(self.h, self.w, 4)  # BGRA


def bbox(mask):
    ys, xs = np.nonzero(mask)
    if len(xs) < 200:
        return None
    # 以中位數為中心取 ±25–75 百分位，零星的同色像素不會拉偏中心
    x0, x1 = np.percentile(xs, [25, 75])
    y0, y1 = np.percentile(ys, [25, 75])
    return float(x0), float(y0), float(x1), float(y1), int(len(xs))


def locate():
    vx, vy = user32.GetSystemMetrics(76), user32.GetSystemMetrics(77)
    vw, vh = user32.GetSystemMetrics(78), user32.GetSystemMetrics(79)
    img = Grab(vx, vy, vw, vh).grab().astype(np.int16)
    b, g, r = img[:, :, 0], img[:, :, 1], img[:, :, 2]
    mag = bbox((r > 190) & (b > 190) & (g < 90))
    cya = None
    if mag:
        # 青色只在洋紅塊所在的那幾列找，避免桌面其他青色像素干擾
        rows = np.zeros(r.shape, bool)
        rows[int(mag[1]):int(mag[3]) + 1, int(mag[2]):] = True
        cya = bbox(rows & (r < 130) & (g > 170) & (b > 170))
    if not mag or not cya:
        raise SystemExit("anchors not found: magenta=%s cyan=%s" % (mag, cya))
    mx, my = (mag[0] + mag[2]) / 2 + vx, (mag[1] + mag[3]) / 2 + vy
    cx, cy = (cya[0] + cya[2]) / 2 + vx, (cya[1] + cya[3]) / 2 + vy
    pitch = (cx - mx) / (BITS + 1)
    return {"mx": mx, "my": my, "cx": cx, "cy": cy, "pitch": pitch, "mag": mag, "cya": cya}


def sync(host, script, n=40):
    p = subprocess.Popen(
        ["ssh", "-o", "BatchMode=yes", host, "python3", "-u", script],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE,
    )
    best = None
    for _ in range(n):
        t0 = clk()
        p.stdin.write(b"x\n")
        p.stdin.flush()
        line = p.stdout.readline()
        t1 = clk()
        rtt = t1 - t0
        off = float(line) - (t0 + t1) / 2
        if best is None or rtt < best[0]:
            best = (rtt, off)
        time.sleep(0.01)
    p.stdin.close()
    p.wait(timeout=5)
    return {"rtt_ms": best[0] * 1000, "offset_s": best[1]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=float, default=30)
    ap.add_argument("--host", required=True)
    ap.add_argument("--echo", default="rustdesk-test/timeecho.py")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    geo = locate()
    pitch = geo["pitch"]
    x0 = int(round(geo["mx"]))
    y0 = int(round(geo["my"])) - 3
    w = int(round(geo["cx"] - geo["mx"]))
    h = int(round(pitch * 1.75)) + 6
    g = Grab(x0, y0, w, h)
    bx = [int(round(pitch * (i + 1))) for i in range(BITS)]
    px, py = w // 2, h - 4

    s0 = sync(args.host, args.echo)

    clicks = []
    stop = threading.Event()

    def mouse():
        prev = False
        while not stop.is_set():
            down = bool(user32.GetAsyncKeyState(1) & 0x8000)
            if down and not prev:
                clicks.append(clk())
            prev = down
            time.sleep(0.0005)

    th = threading.Thread(target=mouse, daemon=True)
    th.start()

    events = []
    last = None
    samples = 0
    start = clk()
    while True:
        ta = clk()
        img = g.grab()
        tb = clk()
        code = 0
        for i in range(BITS):
            if img[1:6, bx[i] - 2:bx[i] + 3, :3].mean() > 128:
                code |= 1 << i
        pp = img[py - 2:py + 3, px - 2:px + 3, :3].reshape(-1, 3).mean(axis=0)
        pad = 1 if pp[0] > pp[2] else 0  # B > R → 藍
        cur = (code, pad)
        if cur != last:
            events.append([(ta + tb) / 2, code, pad])
            last = cur
        samples += 1
        if tb - start >= args.seconds:
            break
    dur = clk() - start
    stop.set()
    s1 = sync(args.host, args.echo)
    json.dump(
        {"geo": geo, "sync_before": s0, "sync_after": s1, "duration_s": dur, "samples": samples,
         "sample_period_ms": dur / samples * 1000, "events": events, "clicks": clicks},
        open(args.out, "w"),
    )
    print("pitch=%.1f samples=%d period=%.2fms events=%d clicks=%d rtt=%.2f/%.2fms offset=%.4f/%.4fs" % (
        pitch, samples, dur / samples * 1000, len(events), len(clicks),
        s0["rtt_ms"], s1["rtt_ms"], s0["offset_s"], s1["offset_s"]))


if __name__ == "__main__":
    main()
