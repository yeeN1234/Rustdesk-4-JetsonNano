// Tegra hardware H.264 / H.265 for RustDesk's EncoderCfg::HW path:
// appsrc -> nvvidconv -> nvv4l2h264enc | nvv4l2h265enc -> appsink.
// The encoders emit Annex-B access units, which is what RustDesk's H264s/H265s
// messages carry. Unlike nvv4l2vp8enc, their bitrate can be changed while PLAYING.
use super::codec::{EncoderApi, EncoderCfg, HwEncoderConfig};
use super::convert::get_vpx_i420_stride;
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app::{AppSink, AppSrc};
use hbb_common::{
    anyhow::anyhow,
    bytes::Bytes,
    log,
    message_proto::{EncodedVideoFrame, EncodedVideoFrames, Message, VideoFrame},
    ResultType,
};
use std::sync::atomic::{AtomicBool, Ordering};

pub const H264_NAME: &str = "jetson-nvv4l2h264enc";
pub const H265_NAME: &str = "jetson-nvv4l2h265enc";

// Set after a hardware failure so the codec is no longer offered or negotiated.
static FAILED: AtomicBool = AtomicBool::new(false);

lazy_static::lazy_static! {
    static ref PRESENT: (bool, bool) = {
        // Runtime kill switch: RUSTDESK_JETSON_H26X=0 hides both codecs.
        if std::env::var("RUSTDESK_JETSON_H26X").map_or(false, |v| v == "0") || gst::init().is_err() {
            (false, false)
        } else {
            (
                gst::ElementFactory::find("nvv4l2h264enc").is_some(),
                gst::ElementFactory::find("nvv4l2h265enc").is_some(),
            )
        }
    };
}

/// (h264, h265) usable right now.
pub fn available() -> (bool, bool) {
    if FAILED.load(Ordering::Relaxed) {
        (false, false)
    } else {
        *PRESENT
    }
}

pub fn is_jetson_name(name: &str) -> bool {
    name == H264_NAME || name == H265_NAME
}

pub fn mark_failed() {
    FAILED.store(true, Ordering::Relaxed);
}

/// True when the first VCL NAL unit of an Annex-B access unit is an IDR/IRAP picture.
pub fn is_key(h265: bool, data: &[u8]) -> bool {
    let mut i = 0;
    while i + 3 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            let header = data[i + 3];
            if h265 {
                let t = (header >> 1) & 0x3f;
                if t < 32 {
                    return (16..=23).contains(&t);
                }
            } else {
                let t = header & 0x1f;
                if t == 5 {
                    return true;
                }
                if (1..=4).contains(&t) {
                    return false;
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    false
}

struct Stats {
    since: std::time::Instant,
    frames: u32,
    total_us: u64,
    max_us: u64,
    bytes: u64,
}

impl Stats {
    fn new() -> Self {
        Self { since: std::time::Instant::now(), frames: 0, total_us: 0, max_us: 0, bytes: 0 }
    }
    fn add(&mut self, name: &str, us: u64, bytes: usize) {
        self.frames += 1;
        self.total_us += us;
        self.max_us = self.max_us.max(us);
        self.bytes += bytes as u64;
        let secs = self.since.elapsed().as_secs_f64();
        if secs >= 5.0 {
            log::info!(
                "{} hw: {} frames in {:.1}s ({:.1} fps), encode avg {:.1} ms, max {:.1} ms, {:.0} kbit/s",
                name,
                self.frames,
                secs,
                self.frames as f64 / secs,
                self.total_us as f64 / self.frames as f64 / 1000.0,
                self.max_us as f64 / 1000.0,
                self.bytes as f64 * 8.0 / secs / 1000.0
            );
            *self = Self::new();
        }
    }
}

pub struct JetsonH26x {
    cfg: HwEncoderConfig,
    h265: bool,
    pipe: gst::Pipeline,
    input: AppSrc,
    output: AppSink,
    encoder: gst::Element,
    bitrate: u32, // kbit/s currently set on the encoder
    stats: Stats,
}

impl Drop for JetsonH26x {
    fn drop(&mut self) {
        let _ = self.pipe.set_state(gst::State::Null);
    }
}

impl JetsonH26x {
    fn fail<T>(&self, e: hbb_common::anyhow::Error) -> ResultType<T> {
        // A broken hardware path must not stall the session: stop offering the codec and
        // let the video service notice the codec change and rebuild with VP8.
        log::warn!("{} failed, falling back to VP8: {}", self.cfg.name, e);
        mark_failed();
        super::codec::jetson_h26x_fallback();
        Err(e)
    }

    fn encode(&mut self, frame: &[u8], ms: i64) -> ResultType<(Message, usize)> {
        if ms < 0 {
            return Err(anyhow!("negative PTS"));
        }
        let (w, h) = (self.cfg.width, self.cfg.height);
        let (_, _, ys, cs, u, v) = get_vpx_i420_stride(w, h, super::STRIDE_ALIGN);
        let mut pixels = Vec::with_capacity(w * h * 3 / 2);
        for (offset, stride, width, rows) in [(0, ys, w, h), (u, cs, w / 2, h / 2), (v, cs, w / 2, h / 2)] {
            for row in 0..rows {
                let start = offset + row * stride;
                pixels.extend_from_slice(
                    frame.get(start..start + width).ok_or_else(|| anyhow!("short I420 plane"))?,
                );
            }
        }
        let pts = gst::ClockTime::from_mseconds(ms as u64);
        let mut raw = gst::Buffer::from_mut_slice(pixels);
        raw.make_mut().set_pts(pts);
        self.input.push_buffer(raw)?;
        let sample = self
            .output
            .try_pull_sample(gst::ClockTime::from_mseconds(300))
            .ok_or_else(|| anyhow!("output timed out"))?;
        let packet = sample.get_buffer().ok_or_else(|| anyhow!("empty sample"))?;
        if packet.get_pts() != pts {
            return Err(anyhow!("PTS mismatch"));
        }
        let data = packet.map_readable()?;
        let payload = data.as_slice();
        if payload.len() < 5 {
            return Err(anyhow!("short access unit"));
        }
        let encoded = EncodedVideoFrame {
            data: Bytes::copy_from_slice(payload),
            key: is_key(self.h265, payload),
            pts: ms,
            ..Default::default()
        };
        let frames = EncodedVideoFrames { frames: vec![encoded].into(), ..Default::default() };
        let mut vf = VideoFrame::new();
        if self.h265 {
            vf.set_h265s(frames);
        } else {
            vf.set_h264s(frames);
        }
        let mut msg = Message::new();
        msg.set_video_frame(vf);
        Ok((msg, payload.len()))
    }
}

impl EncoderApi for JetsonH26x {
    fn new(config: EncoderCfg) -> ResultType<Self> {
        let cfg = match config {
            EncoderCfg::HW(cfg) if is_jetson_name(&cfg.name) => cfg,
            _ => return Err(anyhow!("expected a Jetson H.264/H.265 config")),
        };
        let h265 = cfg.name == H265_NAME;
        let (h264_ok, h265_ok) = available();
        if !(if h265 { h265_ok } else { h264_ok }) {
            return Err(anyhow!("{} is not available", cfg.name));
        }
        // Packed I420 matches GStreamer's default plane alignment for these sizes.
        if cfg.width == 0 || cfg.height == 0 || cfg.width % 8 != 0 || cfg.height % 2 != 0 || cfg.bitrate <= 0 {
            return Err(anyhow!("unsupported Jetson geometry or bitrate"));
        }
        gst::init()?;
        let bitrate = cfg.bitrate as u32;
        let bps = bitrate.checked_mul(1000).ok_or_else(|| anyhow!("bitrate overflow"))?;
        // poc-type=2 and the VUI tell decoders there is no frame reordering, so they
        // can output each picture immediately.
        let element = if h265 {
            "nvv4l2h265enc name=encoder"
        } else {
            "nvv4l2h264enc name=encoder profile=4 poc-type=2"
        };
        let description = format!(
            "appsrc name=input is-live=true format=time ! video/x-raw,format=I420,width={},height={},framerate=30/1 ! nvvidconv ! video/x-raw(memory:NVMM),format=I420 ! {} bitrate={} control-rate=1 iframeinterval=3600 idrinterval=3600 maxperf-enable=true insert-sps-pps=true insert-vui=true ! appsink name=output sync=false async=false max-buffers=1",
            cfg.width, cfg.height, element, bps
        );
        let pipe = gst::parse_launch(&description)?
            .downcast::<gst::Pipeline>()
            .map_err(|_| anyhow!("expected pipeline"))?;
        let input = pipe
            .get_by_name("input")
            .and_then(|e| e.downcast::<AppSrc>().ok())
            .ok_or_else(|| anyhow!("missing appsrc"))?;
        let output = pipe
            .get_by_name("output")
            .and_then(|e| e.downcast::<AppSink>().ok())
            .ok_or_else(|| anyhow!("missing appsink"))?;
        let encoder = pipe.get_by_name("encoder").ok_or_else(|| anyhow!("missing encoder"))?;
        let this = Self { cfg, h265, pipe, input, output, encoder, bitrate, stats: Stats::new() };
        this.pipe.set_state(gst::State::Playing)?;
        Ok(this)
    }

    fn use_yuv(&self) -> bool {
        true
    }

    fn encode_to_message(&mut self, frame: &[u8], ms: i64) -> ResultType<Message> {
        let started = std::time::Instant::now();
        match self.encode(frame, ms) {
            Ok((msg, bytes)) => {
                let name = if self.h265 { "Jetson H265" } else { "Jetson H264" };
                self.stats.add(name, started.elapsed().as_micros() as u64, bytes);
                Ok(msg)
            }
            Err(e) => self.fail(e),
        }
    }

    fn set_bitrate(&mut self, bitrate: u32) -> ResultType<()> {
        if bitrate == 0 || bitrate == self.bitrate {
            return Ok(());
        }
        let bps = bitrate.checked_mul(1000).ok_or_else(|| anyhow!("bitrate overflow"))?;
        // Applied by the V4L2 encoder while PLAYING; no pipeline rebuild, no keyframe.
        self.encoder.set_property("bitrate", &bps)?;
        self.bitrate = bitrate;
        Ok(())
    }
}
