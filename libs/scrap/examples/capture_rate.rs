// Polls the primary X11 display through RustDesk's capturer and reports how often the
// screen content actually changed, plus the cost of one capture (+BGRA->I420 if yuv=1).
// usage: capture_rate <seconds> <yuv 0|1> [poll_hz]
use scrap::{Capturer, Display, TraitCapturer};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (secs, yuv) = (a[0], a[1] != 0);
    let hz = *a.get(2).unwrap_or(&120);
    let d = Display::primary().unwrap();
    let (w, h) = (d.width(), d.height());
    let mut c = Capturer::new(d, yuv).unwrap();
    let (mut changed, mut same, mut busy) = (0u32, 0u32, 0f64);
    let start = Instant::now();
    let mut i = 0u64;
    while start.elapsed().as_secs() < secs {
        let t = Instant::now();
        match c.frame(Duration::from_millis(0)) {
            Ok(_) => changed += 1,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => same += 1,
            Err(e) => panic!("{}", e),
        }
        busy += t.elapsed().as_secs_f64();
        i += 1;
        let due = Duration::from_secs_f64(i as f64 / hz as f64);
        if let Some(s) = due.checked_sub(start.elapsed()) { std::thread::sleep(s); }
    }
    let wall = start.elapsed().as_secs_f64();
    println!("{}x{} yuv={} polls={} poll_hz={:.1} changed_fps={:.1} capture_avg_ms={:.2}",
        w, h, yuv, changed + same, (changed + same) as f64 / wall, changed as f64 / wall,
        busy * 1e3 / (changed + same) as f64);
}
