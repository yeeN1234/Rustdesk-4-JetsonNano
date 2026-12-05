#!/usr/bin/env python3
"""Jetson 端拖曳視窗測試。

開一個洋紅色的一般視窗（有標題列，交給視窗管理員管理），用 XTest 按住標題列，
以固定速度左右拖曳。每一步記錄：
  P <t> <x>   指標被移到的 x（等於視窗中心應該在的 x）
  W <t> <x>   當下 X server 回報的視窗中心 x（視窗管理員已處理到哪）
"""
import argparse
import ctypes
import threading
import time
import tkinter as tk

GRAB_DX = 150  # 按在視窗內容左緣右方 150 px，也就是 300 px 寬視窗的中心


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=float, default=20)
    ap.add_argument("--speed", type=float, default=400, help="px/s")
    ap.add_argument("--span", type=int, default=800)
    ap.add_argument("--x", type=int, default=200)
    ap.add_argument("--y", type=int, default=500)
    ap.add_argument("--hz", type=float, default=60)
    ap.add_argument("--log", required=True)
    ap.add_argument("--idle", action="store_true", help="只記錄，不注入；由遠端使用者拖曳")
    args = ap.parse_args()

    root = tk.Tk()
    root.title("drag-test")
    root.geometry("300x200+%d+%d" % (args.x, args.y))
    root.configure(bg="#ff00ff")
    root.update()
    wid = root.winfo_id()
    done = threading.Event()

    def worker():
        X = ctypes.CDLL("libX11.so.6")
        T = ctypes.CDLL("libXtst.so.6")
        X.XOpenDisplay.restype = ctypes.c_void_p
        X.XDefaultRootWindow.restype = ctypes.c_ulong
        X.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
        d = ctypes.c_void_p(X.XOpenDisplay(None))
        rw = X.XDefaultRootWindow(d)
        cx, cy, child = ctypes.c_int(), ctypes.c_int(), ctypes.c_ulong()

        def winx():
            X.XTranslateCoordinates(d, ctypes.c_ulong(wid), ctypes.c_ulong(rw), 0, 0,
                                    ctypes.byref(cx), ctypes.byref(cy), ctypes.byref(child))
            return cx.value, cy.value

        log = open(args.log, "w")
        if args.idle:
            # 被動模式：不注入輸入，只記錄指標與視窗位置的每次變化（Q＝指標 x，W＝視窗中心 x）
            X.XQueryPointer.argtypes = [ctypes.c_void_p, ctypes.c_ulong] + [ctypes.c_void_p] * 7
            r1, r2 = ctypes.c_ulong(), ctypes.c_ulong()
            qx, qy, wx_, wy_, mask = (ctypes.c_int(), ctypes.c_int(), ctypes.c_int(),
                                      ctypes.c_int(), ctypes.c_uint())
            lq = lw = None
            end = time.time() + args.seconds
            while time.time() < end:
                X.XQueryPointer(d, rw, ctypes.byref(r1), ctypes.byref(r2), ctypes.byref(qx),
                                ctypes.byref(qy), ctypes.byref(wx_), ctypes.byref(wy_),
                                ctypes.byref(mask))
                now = time.time()
                if qx.value != lq:
                    lq = qx.value
                    log.write("Q %.6f %d %d\n" % (now, lq, mask.value))
                w = winx()[0] + GRAB_DX
                if w != lw:
                    lw = w
                    log.write("W %.6f %d\n" % (time.time(), w))
                time.sleep(0.001)
            log.close()
            done.set()
            return
        time.sleep(2)
        x0, y0 = winx()
        px, py = x0 + GRAB_DX, y0 - 12
        log.write("# client=%d,%d grab=%d,%d speed=%g span=%d\n" % (x0, y0, px, py, args.speed, args.span))
        T.XTestFakeMotionEvent(d, -1, px, py, 0)
        X.XFlush(d)
        time.sleep(0.3)
        T.XTestFakeButtonEvent(d, 1, 1, 0)
        X.XFlush(d)
        time.sleep(0.3)
        period = 2.0 * args.span / args.speed
        start = time.time()
        n = 0
        while True:
            t = time.time() - start
            if t >= args.seconds:
                break
            ph = (t % period) / period
            off = args.span * (2 * ph if ph < 0.5 else 2 - 2 * ph)
            x = int(round(px + off))
            T.XTestFakeMotionEvent(d, -1, x, py, 0)
            X.XFlush(d)
            log.write("P %.6f %d\n" % (time.time(), x))
            wx, _ = winx()
            log.write("W %.6f %d\n" % (time.time(), wx + GRAB_DX))
            n += 1
            time.sleep(max(0.0, start + n / args.hz - time.time()))
        T.XTestFakeButtonEvent(d, 1, 0, 0)
        X.XFlush(d)
        time.sleep(0.5)
        log.close()
        done.set()

    threading.Thread(target=worker, daemon=True).start()

    def poll():
        if done.is_set():
            root.destroy()
        else:
            root.after(100, poll)

    poll()
    root.mainloop()


if __name__ == "__main__":
    main()
