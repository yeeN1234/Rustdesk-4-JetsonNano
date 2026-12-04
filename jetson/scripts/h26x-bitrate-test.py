#!/usr/bin/env python3
"""獨立管線測試：nvv4l2h264enc / nvv4l2h265enc 能否在 PLAYING 中改碼率，以及 force-IDR、
關鍵幀旗標、SPS/PPS 是否如預期。

用法：h26x-bitrate-test.py h264|h265|vp8
前 4 秒 8 Mbps，接著設成 1 Mbps 跑 4 秒，再 force-IDR 一次。每秒印輸出位元率與關鍵幀數。
"""
import sys
import time

import gi

gi.require_version("Gst", "1.0")
from gi.repository import Gst  # noqa: E402

codec = sys.argv[1]
Gst.init(None)
extra = "" if codec == "vp8" else "insert-sps-pps=true insert-vui=true"
if codec == "h264":
    extra += " profile=4 poc-type=2"
desc = ("videotestsrc is-live=true pattern=snow ! video/x-raw,format=I420,width=1280,height=720,framerate=30/1 ! "
        "nvvidconv ! video/x-raw(memory:NVMM),format=I420 ! nvv4l2%senc name=enc bitrate=8000000 iframeinterval=3600 "
        "idrinterval=3600 maxperf-enable=true %s ! appsink name=out sync=false emit-signals=false max-buffers=4" % (codec, extra))
if codec == "vp8":
    desc = desc.replace("idrinterval=3600 ", "")
pipe = Gst.parse_launch(desc)
enc, out = pipe.get_by_name("enc"), pipe.get_by_name("out")
pipe.set_state(Gst.State.PLAYING)
start = time.time()
sec, nbytes, nkey, nfr, changed, forced, first = 0, 0, 0, 0, False, False, True
while time.time() - start < 12:
    s = out.emit("try-pull-sample", 500 * Gst.MSECOND)
    if s is None:
        continue
    b = s.get_buffer()
    key = not (b.get_flags() & Gst.BufferFlags.DELTA_UNIT)
    ok, m = b.map(Gst.MapFlags.READ)
    head = bytes(m.data[:48])
    if first:
        print("caps:", s.get_caps().to_string())
        print("first bytes:", head.hex())
        first = False
    if key and nfr:
        print("  key frame at %.2fs, %d bytes, head %s" % (time.time() - start, m.size, head[:8].hex()))
    nbytes += m.size
    b.unmap(m)
    nkey += key
    nfr += 1
    t = time.time() - start
    if int(t) > sec:
        print("t=%2d  %.2f Mbit/s  frames=%d keys=%d  prop bitrate=%d" % (
            sec, nbytes * 8 / 1e6, nfr, nkey, enc.get_property("bitrate")))
        sec, nbytes, nkey, nfr = int(t), 0, 0, 0
    if t > 4 and not changed:
        enc.set_property("bitrate", 1000000)
        changed = True
        print("-- set bitrate=1000000 while PLAYING")
    if t > 8 and not forced:
        enc.emit("force-IDR")
        forced = True
        print("-- force-IDR")
pipe.set_state(Gst.State.NULL)
