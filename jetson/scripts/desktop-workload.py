"""Display a timed X11 animation at a fixed rate and report frames presented.

Each frame is drawn and flushed synchronously (update_idletasks), so `drawn` counts
frames handed to the X server, and overruns are reported instead of silently merged.
--light draws only moving blocks (cheap to render); the default also scrolls text.
"""
import argparse
import time
import tkinter as tk

parser = argparse.ArgumentParser()
parser.add_argument("--seconds", type=int, default=30)
parser.add_argument("--hz", type=int, default=30)
parser.add_argument("--static", action="store_true")
parser.add_argument("--light", action="store_true")
args = parser.parse_args()
if args.seconds < 1:
    parser.error("seconds must be positive")

root = tk.Tk()
root.title("RustDesk desktop benchmark")
root.geometry("960x540+20+40")
canvas = tk.Canvas(root, background="#162537", highlightthickness=0)
canvas.pack(fill="both", expand=True)
rows = [] if args.light else [
    canvas.create_text(40, i * 34, anchor="w", fill="#e8eef5", font=("monospace", 16), text="")
    for i in range(17)]
bars = [canvas.create_rectangle(0, 0, 0, 0, fill=c, outline="") for c in ("#3a7bd5", "#4caf50", "#e05263")]
ball = canvas.create_oval(0, 0, 40, 40, fill="#f7bb47", outline="")
marker = canvas.create_rectangle(870, 10, 950, 75, fill="#345577")
counter = canvas.create_text(880, 110, anchor="w", fill="#ffffff", font=("monospace", 14), text="")
canvas.bind("<ButtonPress-1>", lambda _: canvas.itemconfigure(marker, fill="#ffffff"))
canvas.bind("<ButtonRelease-1>", lambda _: canvas.itemconfigure(marker, fill="#345577"))
last = -1
drawn = 0
late = 0


def update():
    global last, drawn, late
    elapsed = time.monotonic() - start
    if elapsed >= args.seconds:
        root.destroy()
        return
    frame = int(elapsed * args.hz)
    if last < 0 or (not args.static and frame > last):
        if last >= 0 and frame > last + 1:
            late += frame - last - 1
        for i, row in enumerate(rows):
            line = i + frame // 17
            canvas.coords(row, 40, i * 34 - (frame * 2) % 34)
            canvas.itemconfigure(row, text="Line {:05d}    RustDesk X11    0123456789".format(line))
        for i, bar in enumerate(bars):
            x = (frame * (5 + 3 * i)) % 760
            canvas.coords(bar, x, 150 + i * 120, x + 180, 230 + i * 120)
        x, y = (frame * 9) % 890, (frame * 4) % 480
        canvas.coords(ball, x, y, x + 40, y + 40)
        canvas.itemconfigure(counter, text="{:05d}".format(frame))
        root.update_idletasks()
        drawn += 1
        last = frame
    elapsed = time.monotonic() - start
    delay = args.seconds - elapsed if args.static else (int(elapsed * args.hz) + 1) / args.hz - elapsed
    root.after(max(1, int(delay * 1000)), update)


root.update()
start = time.monotonic()
update()
root.mainloop()
print("duration_s={:.3f} drawn={} skipped={} hz={} light={} static={}".format(
    time.monotonic() - start, drawn, late, args.hz, args.light, args.static))
