use super::codec::{EncoderApi, EncoderCfg};
use super::convert::get_vpx_i420_stride;
use super::vpxcodec::{VpxEncoder, VpxEncoderConfig, VpxVideoCodecId};
use gstreamer as gst;
use gst::prelude::*;
use gstreamer_app::{AppSink, AppSrc};
use hbb_common::{anyhow::anyhow, bytes::Bytes, log, message_proto::{EncodedVideoFrame, Message}, ResultType};

pub struct JetsonVp8 {
    cfg: VpxEncoderConfig,
    hw: Option<Pipeline>,
    software: Option<VpxEncoder>,
    stats: Stats,
}

// Per-frame wall time of the hardware path, reported every 5 seconds.
struct Stats { since: std::time::Instant, frames: u32, total_us: u64, max_us: u64 }

impl Stats {
    fn new() -> Self { Self { since: std::time::Instant::now(), frames: 0, total_us: 0, max_us: 0 } }
    fn add(&mut self, us: u64) {
        self.frames += 1;
        self.total_us += us;
        self.max_us = self.max_us.max(us);
        let secs = self.since.elapsed().as_secs_f64();
        if secs >= 5.0 {
            log::info!("Jetson VP8 hw: {} frames in {:.1}s ({:.1} fps), encode avg {:.1} ms, max {:.1} ms",
                self.frames, secs, self.frames as f64 / secs,
                self.total_us as f64 / self.frames as f64 / 1000.0, self.max_us as f64 / 1000.0);
            *self = Self::new();
        }
    }
}

struct Pipeline {
    pipe: gst::Pipeline,
    input: AppSrc,
    output: AppSink,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        let _ = self.pipe.set_state(gst::State::Null);
    }
}

impl Pipeline {
    fn new(cfg: VpxEncoderConfig) -> ResultType<Self> {
        // Packed I420 matches GStreamer's default plane alignment for these sizes.
        if cfg.width == 0 || cfg.height == 0 || cfg.width % 8 != 0 || cfg.height % 2 != 0 {
            return Err(anyhow!("unsupported Jetson I420 geometry"));
        }
        gst::init()?;
        let description = format!(
            "appsrc name=input is-live=true format=time ! video/x-raw,format=I420,width={},height={},framerate=30/1 ! nvvidconv ! video/x-raw(memory:NVMM),format=I420 ! nvv4l2vp8enc bitrate={} iframeinterval=3600 maxperf-enable=true ! appsink name=output sync=false async=false max-buffers=1",
            cfg.width, cfg.height, cfg.bitrate.checked_mul(1000).ok_or_else(|| anyhow!("bitrate overflow"))?
        );
        let pipe = gst::parse_launch(&description)?.downcast::<gst::Pipeline>().map_err(|_| anyhow!("expected pipeline"))?;
        let input = pipe.get_by_name("input").and_then(|e| e.downcast::<AppSrc>().ok()).ok_or_else(|| anyhow!("missing appsrc"))?;
        let output = pipe.get_by_name("output").and_then(|e| e.downcast::<AppSink>().ok()).ok_or_else(|| anyhow!("missing appsink"))?;
        let pipeline = Self { pipe, input, output };
        pipeline.pipe.set_state(gst::State::Playing)?;
        Ok(pipeline)
    }

    fn encode(&self, cfg: VpxEncoderConfig, frame: &[u8], ms: i64) -> ResultType<Message> {
        if ms < 0 { return Err(anyhow!("negative PTS")); }
        let (w, h) = (cfg.width as usize, cfg.height as usize);
        let (_, _, ys, cs, u, v) = get_vpx_i420_stride(w, h, super::STRIDE_ALIGN);
        let mut pixels = Vec::with_capacity(w * h * 3 / 2);
        for (offset, stride, width, rows) in [(0, ys, w, h), (u, cs, w / 2, h / 2), (v, cs, w / 2, h / 2)] {
            for row in 0..rows {
                let start = offset + row * stride;
                pixels.extend_from_slice(frame.get(start..start + width).ok_or_else(|| anyhow!("short I420 plane"))?);
            }
        }
        let pts = gst::ClockTime::from_mseconds(ms as u64);
        let mut raw = gst::Buffer::from_mut_slice(pixels);
        raw.make_mut().set_pts(pts);
        self.input.push_buffer(raw)?;
        let sample = self.output.try_pull_sample(gst::ClockTime::from_mseconds(300)).ok_or_else(|| anyhow!("VP8 output timed out"))?;
        let packet = sample.get_buffer().ok_or_else(|| anyhow!("empty sample"))?;
        if packet.get_pts() != pts { return Err(anyhow!("VP8 PTS mismatch")); }
        let data = packet.map_readable()?;
        let payload = data.as_slice();
        if payload.len() < 3 { return Err(anyhow!("short VP8 header")); }
        let key = payload[0] & 1 == 0;
        if key && (payload.len() < 10 || payload[3..6] != [0x9d, 1, 0x2a]) { return Err(anyhow!("invalid VP8 keyframe")); }
        let frame = EncodedVideoFrame { data: Bytes::copy_from_slice(payload), key, pts: ms, ..Default::default() };
        Ok(VpxEncoder::create_msg(VpxVideoCodecId::VP8, vec![frame]))
    }
}

impl EncoderApi for JetsonVp8 {
    fn new(config: EncoderCfg) -> ResultType<Self> {
        let cfg = match config { EncoderCfg::VPX(cfg) if cfg.codec == VpxVideoCodecId::VP8 => cfg, _ => return Err(anyhow!("expected VP8")) };
        // Runtime kill switch: RUSTDESK_JETSON_VP8=0 keeps the stock libvpx encoder.
        if std::env::var("RUSTDESK_JETSON_VP8").map_or(false, |v| v == "0") { return Err(anyhow!("disabled by RUSTDESK_JETSON_VP8=0")); }
        Ok(Self { cfg, hw: Some(Pipeline::new(cfg)?), software: None, stats: Stats::new() })
    }

    fn use_yuv(&self) -> bool { true }

    fn encode_to_message(&mut self, frame: &[u8], ms: i64) -> ResultType<Message> {
        if let Some(hw) = &self.hw {
            let started = std::time::Instant::now();
            match hw.encode(self.cfg, frame, ms) {
                Ok(message) => {
                    self.stats.add(started.elapsed().as_micros() as u64);
                    return Ok(message);
                }
                Err(e) => log::warn!("Jetson VP8 failed, switching to libvpx: {}", e),
            }
            self.hw = None;
        }
        if self.software.is_none() { self.software = Some(VpxEncoder::new(EncoderCfg::VPX(self.cfg))?); }
        self.software.as_mut().unwrap().encode_to_message(frame, ms)
    }

    fn set_bitrate(&mut self, bitrate: u32) -> ResultType<()> {
        if self.cfg.bitrate == bitrate { return Ok(()); }
        if let Some(sw) = &mut self.software {
            self.cfg.bitrate = bitrate;
            return sw.set_bitrate(bitrate);
        }
        // The V4L2 encoder only takes a bitrate before PLAYING, so a change costs a
        // pipeline rebuild and a keyframe. Ignore QoS jitter below 20%.
        let (old, new) = (self.cfg.bitrate as u64, bitrate as u64);
        if self.hw.is_some() && old > 0 && (old.max(new) - old.min(new)) * 5 < old { return Ok(()); }
        self.cfg.bitrate = bitrate;
        self.hw = None;
        match Pipeline::new(self.cfg) {
            Ok(hw) => self.hw = Some(hw),
            Err(e) => log::warn!("Jetson VP8 reconfiguration failed: {}", e),
        }
        Ok(())
    }
}
