// Times RustDesk's Encoder (convert + encode) per frame on a moving test pattern.
// usage: bench_jetson <width> <height> <frames> [fps]   (fps=0: no pacing)
// Set RUSTDESK_JETSON_VP8=0 to force the libvpx path for comparison.
use scrap::{bgra_to_i420, codec::{Encoder, EncoderCfg}, VpxEncoderConfig, VpxVideoCodecId};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<usize> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (w, h, n) = (a[0], a[1], a[2]);
    let fps = *a.get(3).unwrap_or(&0);
    let mut enc = Encoder::new(EncoderCfg::VPX(VpxEncoderConfig {
        width: w as u32, height: h as u32, bitrate: 2300, codec: VpxVideoCodecId::VP8,
    })).unwrap();
    let mut bgra = vec![0u8; w * h * 4];
    for (i, p) in bgra.chunks_mut(4).enumerate() {
        let (x, y) = (i % w, i / w);
        p.copy_from_slice(&[(x / 8) as u8, (y / 4) as u8, ((x ^ y) / 2) as u8, 255]);
    }
    let mut yuv = Vec::new();
    let (mut conv, mut encode, mut max, mut bytes) = (0f64, 0f64, 0f64, 0usize);
    let start = Instant::now();
    for i in 0..n {
        // 96x96 block moving over the pattern plus a scrolling band.
        let (bx, by) = ((i * 9) % (w - 96), (i * 4) % (h - 96));
        for y in 0..96 { let o = ((by + y) * w + bx) * 4; for b in &mut bgra[o..o + 96 * 4] { *b = b.wrapping_add(37); } }
        let band = (i * 16) % (h - 64);
        for b in &mut bgra[band * w * 4..(band + 64) * w * 4] { *b = b.wrapping_add(11); }
        let t = Instant::now();
        bgra_to_i420(w, h, &bgra, &mut yuv);
        let c = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        let msg = enc.encode_to_message(&yuv, (i * 33) as i64).unwrap();
        let e = t.elapsed().as_secs_f64() * 1e3;
        bytes += hbb_common::protobuf::Message::compute_size(&msg) as usize;
        conv += c; encode += e; if i > 0 && e > max { max = e; }
        if fps > 0 {
            let due = Duration::from_secs_f64((i + 1) as f64 / fps as f64);
            if let Some(d) = due.checked_sub(start.elapsed()) { std::thread::sleep(d); }
        }
    }
    let wall = start.elapsed().as_secs_f64();
    println!("{}x{} frames={} wall_fps={:.1} convert_avg_ms={:.2} encode_avg_ms={:.2} encode_max_ms={:.2} avg_frame_bytes={}",
        w, h, n, n as f64 / wall, conv / n as f64, encode / n as f64, max, bytes / n);
}
