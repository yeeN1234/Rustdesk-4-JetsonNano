# RustDesk for Jetson Nano (unofficial fork)

**English** | [繁體中文](README.zh-TW.md)

An unofficial fork of [RustDesk](https://github.com/rustdesk/rustdesk) 1.2.0 (commit `b213fd09`) for a **Jetson Nano used as the controlled side**. It makes RustDesk use the Tegra hardware encoder and fixes pointer events piling up while dragging.

> Not affiliated with or supported by RustDesk. Licensed under AGPL-3.0, same as upstream (see [LICENCE](LICENCE)). For the original project README, see [upstream at 1.2.0](https://github.com/rustdesk/rustdesk/blob/1.2.0/README.md).

## What changed

| Change | Where | Notes |
|---|---|---|
| Hardware VP8 | `libs/scrap/src/common/jetson_vp8.rs` | `nvv4l2vp8enc`; falls back to libvpx on failure. Disable with `RUSTDESK_JETSON_VP8=0` |
| Hardware H.264 / H.265 | `libs/scrap/src/common/jetson_h26x.rs`, `codec.rs` | `nvv4l2h264enc` / `nvv4l2h265enc`; H264 and H265 appear in the client's codec menu; bitrate changes apply at runtime; falls back to VP8 on failure. Disable with `RUSTDESK_JETSON_H26X=0` |
| Pointer-move coalescing | `src/server/connection.rs` | Only the newest of consecutive queued pointer moves is injected; buttons and wheel keep their order. Disable with `RUSTDESK_MOUSE_COALESCE=0` |
| `--cm` executable override | `src/platform/linux.rs` | `RUSTDESK_CM_EXE` points at the official 1.2.0 binary, because this build has no Flutter / Sciter UI |

Everything is behind the `scrap/jetson-vp8` cargo feature and only compiled on aarch64 Linux. The client needs no changes; verified with the stock Windows RustDesk 1.5.3 client. "Auto" still picks VP8; H264 / H265 must be selected in the client.

## Measured results

Test machine: Jetson Nano Developer Kit (Tegra210, 4 GB), Ubuntu 18.04, JetPack 4.6.6 (L4T R32.7.6), GLIBC 2.27; LAN; 1920×1080 desktop.

| 1080p, 60 Hz animated workload | Official 1.2.0 | This fork (hardware VP8) |
|---|---:|---:|
| FPS | 20.6 | 28.0 |
| RustDesk `--server` CPU (100% = one core) | 120.8% | 41.2% |
| Whole-machine CPU busy | 65.5% | 47.0% |
| Click-to-display latency (median) | 114 ms | 81 ms |

| Dragging a window by hand | Official 1.2.0 | This fork |
|---|---:|---:|
| Host pointer lagging behind the client cursor | keeps growing: 18 s behind after a 16 s drag | 10 ms median |

H.264, H.265 and hardware VP8 measured back to back gave similar FPS (24.6 / 26.0 / 27.0) and the same CPU use; the differences are within single-run noise. At 720p the official build already reaches 25.6 FPS, so hardware encoding only lowers CPU there (81.5% → 21.9%), not FPS.

Full numbers, method and raw logs: [jetson/docs/BENCHMARK.md](jetson/docs/BENCHMARK.md), [jetson/docs/FINAL_REPORT.md](jetson/docs/FINAL_REPORT.md), `jetson/logs/` (documents are in Traditional Chinese).

## Recommended system setting: run compton with the xrender backend

This is a setting on the Jetson, not part of the RustDesk code, so cloning this fork does not apply it. The stock LXDE desktop on JetPack starts the compositor as `compton --backend glx -b`. On the Nano the glx backend costs more than any codec choice gains; the xrender backend does not:

| 1080p, H.265 hardware, same session | glx (stock) | xrender | compton off |
|---|---:|---:|---:|
| FPS | 29.1 | 34.0 | about 34 |
| Whole-machine CPU busy | 48.5% | 37.4% | 35.5% |
| Xorg CPU (100% = one core) | 44% | 35% | 30% |
| compton CPU | 39% | 3% | 0 |

To switch the current user to xrender without touching system files:

```bash
mkdir -p ~/.config/autostart
cat > ~/.config/autostart/nvlxde-compton.desktop <<'EOF'
[Desktop Entry]
Type=Application
Name=Compton (X Compositor)
Exec=compton --backend xrender -b
OnlyShowIn=LXDE
EOF
pkill -x compton; compton --backend xrender -b
```

Delete that file and log in again to return to the stock setting.

Turning compton off entirely gives the same FPS, but then a window dragged across RustDesk's own connection-manager window leaves trails until you stop: without a compositor that window has to repaint the uncovered area itself and cannot keep up. With xrender the trails are gone.

xrender was measured twice with the same result; glx and off once each. The absence of trails, the latency and the tearing were judged by eye, not measured. The override file was checked across a reboot and re-login: compton came up with the xrender backend. Details: [jetson/docs/BENCHMARK.md](jetson/docs/BENCHMARK.md).

## Limitations (read first)

- Tested on **one** Jetson Nano; most figures come from a **single** 60-second run.
- Deployed for testing as a temporary override under `/run`. **Permanent installation and reboot behaviour are not verified.**
- The hardware path needs a width divisible by 8 and an even height (1920×1080, 1280×720, 1024×768 are fine; 1366×768 falls back to software encoding).
- This is a non-Flutter build and expects the official RustDesk 1.2.0 package to be installed (it provides the `--cm` UI and the systemd service).
- The release profile has LTO off and `codegen-units=16`, unlike upstream, because of the 4 GB memory limit.
- On this machine the X server only exposes about half of the application's redraw rate to screen capture. That is a capture-side ceiling this fork does not improve.
- Not measured: end-to-end latency of H.264 / H.265, client decoding load, image quality comparison, long-session stability, power draw.
- Based on 1.2.0, so later upstream features and security fixes are missing. Newer official ARM64 packages do not load on GLIBC 2.27; see [jetson/docs/RESEARCH.md](jetson/docs/RESEARCH.md).

## Build

Built natively on the Jetson Nano. It is not a one-command build: a private toolchain has to be prepared first (Rust 1.72.1, vcpkg builds of libvpx / libyuv / libaom / opus, libclang 10, and a few dozen unpacked Ubuntu development packages). Steps are in [jetson/docs/BUILD.md](jetson/docs/BUILD.md) and the package list in `jetson/build-debs.txt`. The first full build takes about an hour; incremental builds take about 7 minutes.

```bash
git clone -b jetson-nano https://github.com/yeeN1234/rustdesk-jetson-nano.git
cd rustdesk-jetson-nano
bash jetson/scripts/build-release.sh <toolchain-dir>     # produces target/release/rustdesk
```

Interface test for the H.264 / H.265 backend:

```bash
cargo build --release -p scrap --example verify_h26x --features jetson-vp8,wayland
./target/release/examples/verify_h26x /tmp/out
```

## Try it and roll back

`jetson/scripts/switch-test.sh` copies the binary to `/run/rustdesk-test/` and starts it through a temporary systemd override. It does not touch `/usr/bin/rustdesk` or the existing configuration, so the ID, password, self-hosted server and key are kept. A reboot or `rollback-test.sh` returns to the official build.

```bash
sha256sum target/release/rustdesk
sudo jetson/scripts/switch-test.sh target/release/rustdesk <sha256-from-the-line-above>
sudo jetson/scripts/rollback-test.sh        # roll back
```

Details and the rollback drill are in [jetson/docs/ROLLBACK.md](jetson/docs/ROLLBACK.md).

## Layout

- `jetson/docs/`: benchmark, build, rollback, research and acceptance report (Traditional Chinese)
- `jetson/scripts/`: build, switch / rollback, measurement and latency probes
- `jetson/patches/`: the same changes as patch files for a clean official 1.2.0 tree (order: `jetson-vp8` → `jetson-h26x` → `mouse-coalesce`)
- `jetson/logs/`: raw measurement logs
- `CHANGELOG.md`, `VERSION`: this fork's own changelog and version number (unrelated to upstream's 1.2.0)

## Star History

[![Star History Chart](https://api.star-history.com/svg?repos=yeeN1234/rustdesk-jetson-nano&type=Date)](https://star-history.com/#yeeN1234/rustdesk-jetson-nano&Date)
