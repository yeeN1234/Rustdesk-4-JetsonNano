"""Check synchronous Jetson VP8 encode, payload framing, PTS and CPU decode."""
import gi

gi.require_version("Gst", "1.0")
from gi.repository import Gst

Gst.init(None)
WIDTH, HEIGHT = 1280, 720


def pipeline(caps, codec):
    return Gst.parse_launch(
        'appsrc name=input is-live=true format=time caps="{}" ! {} ! '
        'appsink name=output sync=false async=false max-buffers=1'.format(caps, codec)
    )


def process(pipe, buf):
    result = pipe.get_by_name("input").emit("push-buffer", buf)
    if result != Gst.FlowReturn.OK:
        raise RuntimeError(result)
    sample = pipe.get_by_name("output").emit("try-pull-sample", 2 * Gst.SECOND)
    if sample is None:
        error = pipe.get_bus().pop_filtered(Gst.MessageType.ERROR)
        raise RuntimeError(error.parse_error() if error else "timed out waiting for frame")
    return sample.get_buffer().copy_deep()


def main():
    encoder = pipeline("video/x-raw,format=I420,width=1280,height=720,framerate=30/1",
                       "nvvidconv ! video/x-raw(memory:NVMM),format=I420 ! "
                       "nvv4l2vp8enc bitrate=2000000 iframeinterval=10")
    decoder = pipeline("video/x-vp8", "vp8dec ! video/x-raw,format=I420")
    keys = []
    flag_mismatches = []
    try:
        for pipe in (encoder, decoder):
            pipe.set_state(Gst.State.PLAYING)
        for index in range(32):
            luma = 40 + index * 4
            pixels = bytes([luma]) * (WIDTH * HEIGHT) + bytes([128]) * (WIDTH * HEIGHT // 2)
            raw = Gst.Buffer.new_allocate(None, len(pixels), None)
            raw.fill(0, pixels)
            raw.pts = (1000 + index * 33) * Gst.MSECOND
            raw.duration = 33 * Gst.MSECOND
            packet = process(encoder, raw)
            header = packet.extract_dup(0, min(10, packet.get_size()))
            key = not (header[0] & 1)
            if key != (not packet.has_flags(Gst.BufferFlags.DELTA_UNIT)):
                flag_mismatches.append(index)
            if key:
                assert header[3:6] == bytes.fromhex("9d012a")
                keys.append(index)
            assert packet.pts == raw.pts, (index, packet.pts, raw.pts)
            decoded = process(decoder, packet)
            assert decoded.get_size() == len(pixels)
            assert abs(decoded.extract_dup(WIDTH * HEIGHT // 2, 1)[0] - luma) <= 5
        print("decoded=32 pts_matches=32 keyframes={}".format(keys))
        print("delta_flag_mismatches={}".format(flag_mismatches))
        assert keys and keys[0] == 0
    finally:
        for pipe in (encoder, decoder):
            pipe.set_state(Gst.State.NULL)


if __name__ == "__main__":
    main()
