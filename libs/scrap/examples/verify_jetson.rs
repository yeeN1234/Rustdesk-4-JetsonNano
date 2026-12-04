use hbb_common::message_proto::{message, video_frame};
use scrap::{
    bgra_to_i420, codec::{Encoder, EncoderCfg}, VpxDecoder, VpxDecoderConfig,
    VpxEncoderConfig, VpxVideoCodecId,
};
use std::{fs, path::Path};

fn owns_encoder_fd() -> bool {
    fs::read_dir("/proc/self/fd").unwrap().flatten()
        .filter_map(|entry| fs::read_link(entry.path()).ok())
        .any(|path| path == Path::new("/dev/nvhost-msenc"))
}

fn main() {
    // 1272 is divisible by 8 but has padding with RustDesk's 64-byte Y stride.
    // 1270 exercises the geometry guard and libvpx fallback.
    for (width, expect_hw) in [(1272usize, true), (1270, false)] {
        let height = 720;
        let codec = VpxVideoCodecId::VP8;
        let mut enc = Encoder::new(EncoderCfg::VPX(VpxEncoderConfig {
            width: width as u32, height: height as u32, bitrate: 2000, codec,
        })).unwrap();
        let mut dec = VpxDecoder::new(VpxDecoderConfig { codec, num_threads: 2 }).unwrap();
        let mut bgra = vec![0; width * height * 4];
        let mut yuv = Vec::new();
        for index in 0..12 {
            if index == 6 { enc.set_bitrate(1500).unwrap(); }
            bgra.fill((index * 15) as u8);
            bgra_to_i420(width, height, &bgra, &mut yuv);
            let ms = index * 33;
            let msg = enc.encode_to_message(&yuv, ms).unwrap();
            let vf = match msg.union.unwrap() {
                message::Union::VideoFrame(vf) => vf,
                _ => panic!("missing video frame"),
            };
            let frames = match vf.union.unwrap() {
                video_frame::Union::Vp8s(vp8) => vp8.frames,
                _ => panic!("unexpected codec"),
            };
            assert_eq!(frames.len(), 1);
            let frame = &frames[0];
            assert_eq!(frame.pts, ms);
            assert_eq!(frame.key, frame.data[0] & 1 == 0);
            if index == 0 || (expect_hw && index == 6) { assert!(frame.key); }
            assert_eq!(dec.decode(&frame.data).unwrap().count(), 1);
            assert_eq!(owns_encoder_fd(), expect_hw);
        }
        println!("width={} frames=12 msenc_fd={} decode=ok", width, expect_hw);
    }
}
