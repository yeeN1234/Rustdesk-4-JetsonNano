"""Encode a moving ball, check the encoder device, then decode the bitstream."""
import os
import tempfile
import time
import gi

gi.require_version("Gst", "1.0")
from gi.repository import Gst

Gst.init(None)
COUNT = 120


def drain(description, consume):
    pipe = Gst.parse_launch(description + " ! appsink name=out max-buffers=2 sync=false")
    sink = pipe.get_by_name("out")
    try:
        pipe.set_state(Gst.State.PLAYING)
        count = 0
        while True:
            sample = sink.emit("try-pull-sample", 10 * Gst.SECOND)
            if sample is None:
                error = pipe.get_bus().pop_filtered(Gst.MessageType.ERROR)
                if error:
                    raise RuntimeError(error.parse_error())
                if not sink.get_property("eos"):
                    raise RuntimeError("sample timeout")
                break
            consume(count, sample)
            count += 1
        assert count == COUNT, count
    finally:
        pipe.set_state(Gst.State.NULL)


def has_encoder_fd():
    for fd in os.listdir("/proc/self/fd"):
        try:
            if os.readlink("/proc/self/fd/" + fd) == "/dev/nvhost-msenc":
                return True
        except FileNotFoundError:
            pass
    return False


def test(codec, width, height):
    with tempfile.NamedTemporaryFile() as stream:
        keys = []
        def save(index, sample):
            buf = sample.get_buffer()
            if index == 0:
                assert has_encoder_fd(), "encoder device missing"
            if not buf.has_flags(Gst.BufferFlags.DELTA_UNIT):
                keys.append(index)
            stream.write(buf.extract_dup(0, buf.get_size()))
        start = time.monotonic()
        cpu = time.process_time()
        drain(("videotestsrc pattern=ball num-buffers={} ! video/x-raw,format=I420,"
               "width={},height={},framerate=30/1 ! nvvidconv ! "
               "video/x-raw(memory:NVMM),format=I420 ! nvv4l2{}enc bitrate=2000000 "
               "iframeinterval=30 insert-sps-pps=true ! {}parse ! "
               "video/x-{},stream-format=byte-stream,alignment=au").format(
                   COUNT, width, height, codec, codec, codec), save)
        elapsed = time.monotonic() - start
        cpu = time.process_time() - cpu
        stream.flush()
        size = stream.tell()
        def verify(index, sample):
            caps = sample.get_caps().get_structure(0)
            assert (caps.get_value("width"), caps.get_value("height")) == (width, height)
        drain("filesrc location={} ! {}parse ! avdec_{}".format(stream.name, codec, codec), verify)
        print("{} {}x{} decoded={} msenc=yes fps={:.2f} cpu_s={:.3f} kbps={:.1f} keys={}".format(
            codec, width, height, COUNT, COUNT / elapsed, cpu, size * 8 * 30 / COUNT / 1000, keys), flush=True)


for dimensions in [(1280, 720), (1920, 1080), (1024, 768)]:
    for name in ["h264", "h265"]:
        test(name, *dimensions)
