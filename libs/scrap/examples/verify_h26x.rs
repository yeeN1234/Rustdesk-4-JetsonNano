// Interface test for the Jetson H.264/H.265 backend, through scrap's Encoder::new.
// Usage: verify_h26x <output-dir>
// Writes <dir>/<codec>-<width>x<height>.bin (Annex-B) for an external decode check.
use hbb_common::message_proto::{message, video_frame};
use scrap::{
    bgra_to_i420,
    codec::{Encoder, EncoderCfg, HwEncoderConfig},
    CodecName,
};
use std::{fs, io::Write, path::Path};

fn owns_encoder_fd() -> bool {
    fs::read_dir("/proc/self/fd").unwrap().flatten()
        .filter_map(|entry| fs::read_link(entry.path()).ok())
        .any(|path| path == Path::new("/dev/nvhost-msenc"))
}

// Moving 16x16 blocks with a little noise: busy enough to exercise rate control, but
// compressible, unlike pure noise whose size is pinned by the maximum QP.
fn fill(bgra: &mut [u8], width: usize, index: usize) {
    let mut n = 0x9e3779b9u32 ^ index as u32;
    for (i, px) in bgra.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % width, i / width);
        n ^= n << 13; n ^= n >> 17; n ^= n << 5;
        let block = (((x >> 4) + index) * 37) ^ ((y >> 4) * 91);
        let v = (block as u8).wrapping_add((n & 1) as u8);
        px[0] = v; px[1] = v.wrapping_mul(3); px[2] = !v; px[3] = 255;
    }
}

fn frames_of(msg: hbb_common::message_proto::Message, h265: bool) -> Vec<hbb_common::message_proto::EncodedVideoFrame> {
    let vf = match msg.union.unwrap() { message::Union::VideoFrame(vf) => vf, _ => panic!("missing video frame") };
    match (vf.union.unwrap(), h265) {
        (video_frame::Union::H264s(f), false) => f.frames.into(),
        (video_frame::Union::H265s(f), true) => f.frames.into(),
        _ => panic!("unexpected codec in message"),
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("output dir");
    let enc = Encoder::supported_encoding();
    println!("supported_encoding: h264={} h265={}", enc.h264, enc.h265);
    assert!(enc.h264 && enc.h265);
    for (name, h265) in [("jetson-nvv4l2h264enc", false), ("jetson-nvv4l2h265enc", true)] {
        for (width, height) in [(1280usize, 720usize), (1920, 1080)] {
            let mut enc = Encoder::new(EncoderCfg::HW(HwEncoderConfig {
                name: name.to_owned(), width, height, bitrate: 8000,
            })).unwrap();
            assert!(enc.use_yuv());
            let mut out = fs::File::create(format!("{}/{}-{}x{}.bin", dir, if h265 { "h265" } else { "h264" }, width, height)).unwrap();
            let mut bgra = vec![0; width * height * 4];
            let mut yuv = Vec::new();
            let (mut first, mut second, mut worst_ms) = (0usize, 0usize, 0u128);
            for index in 0..90usize {
                if index == 45 { enc.set_bitrate(1000).unwrap(); }
                fill(&mut bgra, width, index);
                bgra_to_i420(width, height, &bgra, &mut yuv);
                let ms = (index * 33) as i64;
                let started = std::time::Instant::now();
                let frames = frames_of(enc.encode_to_message(&yuv, ms).unwrap(), h265);
                if index > 0 { worst_ms = worst_ms.max(started.elapsed().as_millis()); }
                assert_eq!(frames.len(), 1);
                let frame = &frames[0];
                assert_eq!(frame.pts, ms);
                assert_eq!(frame.key, index == 0, "keyframe only at the start (frame {})", index);
                assert_eq!(&frame.data[..4], &[0, 0, 0, 1]);
                assert!(owns_encoder_fd());
                out.write_all(&frame.data).unwrap();
                // Skip the transition frames right after the change.
                if index < 45 { first += frame.data.len() } else if index >= 60 { second += frame.data.len() }
            }
            let (a, b) = (first as f64 * 8.0 / 1.5 / 1000.0, second as f64 * 8.0 / 1.0 / 1000.0);
            println!("{} {}x{}: 90 frames, msenc_fd=true, 8000 kbit/s asked -> {:.0}, 1000 asked -> {:.0}, worst encode {} ms",
                name, width, height, a, b, worst_ms);
            assert!(b < a * 0.6, "runtime bitrate change had no effect");
        }
    }
    assert!(!owns_encoder_fd(), "encoder released on drop");
    // Unsupported width: must come back as a working VP8 encoder and stop offering H.26x.
    let mut enc = Encoder::new(EncoderCfg::HW(HwEncoderConfig {
        name: "jetson-nvv4l2h264enc".to_owned(), width: 1270, height: 720, bitrate: 2000,
    })).unwrap();
    let mut bgra = vec![0; 1270 * 720 * 4];
    let mut yuv = Vec::new();
    fill(&mut bgra, 1270, 1);
    bgra_to_i420(1270, 720, &bgra, &mut yuv);
    let msg = enc.encode_to_message(&yuv, 0).unwrap();
    let vf = match msg.union.unwrap() { message::Union::VideoFrame(vf) => vf, _ => panic!() };
    assert!(matches!(vf.union.unwrap(), video_frame::Union::Vp8s(_)));
    assert_eq!(Encoder::negotiated_codec(), CodecName::VP8);
    let after = Encoder::supported_encoding();
    assert!(!after.h264 && !after.h265);
    println!("fallback: 1270x720 -> VP8 message, negotiated VP8, H.26x no longer offered");
}
