#!/usr/bin/env python3
"""Jetson 端延遲測試畫面。

上排：洋紅定位塊、10 個黑白位元塊（Gray code 幀計數，每幀只變一格）、青色定位塊。
下排：點擊板，每次左鍵按下就在黃／藍之間切換。
每次繪製後以一次 X 往返（winfo_pointerx）確認 X server 已收到，再記錄時間。

記錄檔格式：
  F <n> <t_drawn>                     幀計數 n 繪製完成時間
  C <k> <t_event> <t_drawn> <xtime>   第 k 次點擊：收到事件、繪製完成、X 事件時間戳
"""
import argparse
import time
import tkinter as tk

BITS = 10
B = 120
H = 400
PAD = ("#ffff00", "#0000ff")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=float, default=600)
    ap.add_argument("--hz", type=float, default=60)
    ap.add_argument("--x", type=int, default=240)
    ap.add_argument("--y", type=int, default=300)
    ap.add_argument("--log", required=True)
    args = ap.parse_args()

    log = open(args.log, "w", buffering=1)
    root = tk.Tk()
    root.overrideredirect(True)
    root.attributes("-topmost", True)
    w = B * (BITS + 2)
    root.geometry("%dx%d+%d+%d" % (w, H, args.x, args.y))
    cv = tk.Canvas(root, width=w, height=H, highlightthickness=0, bg="#404040")
    cv.pack()
    cv.create_rectangle(0, 0, B, B, fill="#ff00ff", outline="")
    bits = [
        cv.create_rectangle(B * (i + 1), 0, B * (i + 2), B, fill="#000000", outline="")
        for i in range(BITS)
    ]
    cv.create_rectangle(B * (BITS + 1), 0, w, B, fill="#00ffff", outline="")
    pad = cv.create_rectangle(0, B + 20, w, H, fill=PAD[0], outline="")

    st = {"n": 0, "gray": 0, "pad": 0, "k": 0, "start": 0.0}

    def tick():
        st["n"] += 1
        n = st["n"]
        m = n & ((1 << BITS) - 1)
        g = m ^ (m >> 1)
        diff = g ^ st["gray"]
        st["gray"] = g
        for i in range(BITS):
            if (diff >> i) & 1:
                cv.itemconfig(bits[i], fill="#ffffff" if (g >> i) & 1 else "#000000")
        root.update_idletasks()
        root.winfo_pointerx()
        now = time.time()
        log.write("F %d %.6f\n" % (n, now))
        if now - st["start"] >= args.seconds:
            root.destroy()
            return
        target = st["start"] + n / args.hz
        root.after(max(1, int((target - time.time()) * 1000)), tick)

    def click(ev):
        t1 = time.time()
        st["pad"] ^= 1
        st["k"] += 1
        cv.itemconfig(pad, fill=PAD[st["pad"]])
        root.update_idletasks()
        root.winfo_pointerx()
        t2 = time.time()
        log.write("C %d %.6f %.6f %d\n" % (st["k"], t1, t2, ev.time))

    cv.bind("<Button-1>", click)
    root.update()
    st["start"] = time.time()
    root.after(1, tick)
    root.mainloop()
    log.close()


if __name__ == "__main__":
    main()
