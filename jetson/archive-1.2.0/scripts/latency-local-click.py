#!/usr/bin/env python3
"""Jetson 本機以 XTest 注入左鍵，量「X 收到輸入 → 應用程式畫完」這一段。

輸出每次注入時間：I <i> <t_inject>；與 latency-target.py 的 C 行配對。
"""
import ctypes
import sys
import time

x = int(sys.argv[1])
y = int(sys.argv[2])
count = int(sys.argv[3]) if len(sys.argv) > 3 else 20

X = ctypes.CDLL("libX11.so.6")
T = ctypes.CDLL("libXtst.so.6")
X.XOpenDisplay.restype = ctypes.c_void_p
d = ctypes.c_void_p(X.XOpenDisplay(None))
if not d:
    sys.exit("cannot open display")
T.XTestFakeMotionEvent(d, -1, x, y, 0)
X.XFlush(d)
time.sleep(0.5)
for i in range(count):
    t0 = time.time()
    T.XTestFakeButtonEvent(d, 1, 1, 0)
    X.XFlush(d)
    print("I %d %.6f" % (i + 1, t0), flush=True)
    time.sleep(0.05)
    T.XTestFakeButtonEvent(d, 1, 0, 0)
    X.XFlush(d)
    time.sleep(0.45)
