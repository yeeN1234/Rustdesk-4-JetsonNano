<div align="center">

# RustDesk for Jetson Nano

**Smooth, hardware-accelerated remote control of your Jetson Nano**<br>
Tegra hardware VP8 / H.264 / H.265 encoding · no more pointer lag while dragging

[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENCE)
[![Platform: Jetson Nano](https://img.shields.io/badge/platform-Jetson%20Nano-76B900?logo=nvidia&logoColor=white)](#measured-results)
[![JetPack 4.6.6](https://img.shields.io/badge/JetPack-4.6.6-76B900)](#measured-results)
[![Upstream: RustDesk 1.2.0](https://img.shields.io/badge/upstream-RustDesk%201.2.0-orange?logo=rust)](https://github.com/rustdesk/rustdesk/tree/1.2.0)
[![GitHub stars](https://img.shields.io/github/stars/yeeN1234/Rustdesk-4-JetsonNano?style=flat&logo=github)](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/stargazers)

**English** · [繁體中文](README.zh-TW.md)

</div>

## Highlights

Jetson Nano, 1920×1080 desktop, LAN, compared against the official 1.2.0 build:

| | Official 1.2.0 | This fork | Change |
|---|---:|---:|---:|
| FPS (60 Hz animated workload) | 20.6 | **28.0** | +36% |
| RustDesk `--server` CPU (100% = one core) | 120.8% | **41.2%** | −66% |
| Click-to-display latency (median) | 114 ms | **81 ms** | −29% |
| Host pointer lag while dragging a window | 18 s and growing | **10 ms** | — |

> [!WARNING]
> **Read before using it.** Tested on a single Jetson Nano and based on 1.2.0, so later upstream security fixes are missing. Full list: [Limitations](#limitations).

> [!NOTE]
> Not affiliated with or supported by RustDesk. Licensed under AGPL-3.0, same as upstream (see [LICENCE](LICENCE)). Forked from RustDesk 1.2.0 (commit `b213fd09`); for the original README, see [upstream at 1.2.0](https://github.com/rustdesk/rustdesk/blob/1.2.0/README.md).

## Contents

- [Install](#install)
- [What changed](#what-changed)
- [Measured results](#measured-results)
- [Limitations](#limitations)
- [Build](#build)
- [Try it and roll back](#try-it-and-roll-back)
- [Tuning: compton xrender backend](#tuning)
- [Repository layout](#repository-layout)

## Install

Download the `.deb` from the [latest release](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases/latest) and install it with apt. It is the complete RustDesk with its own UI; nothing else has to be installed first.

```bash
wget https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases/download/v0.1.2/rustdesk-jetson-nano_1.2.0+jetson0.1.2_arm64.deb
sudo apt install ./rustdesk-jetson-nano_1.2.0+jetson0.1.2_arm64.deb
```

- Needs JetPack 4.6.x with an X11 desktop. Hardware encoding uses `nvidia-l4t-gstreamer`, which JetPack already has.
- If the official RustDesk 1.2.0 is installed, this upgrades it in place: the ID, password, self-hosted server and key are kept.
- If you used `install-permanent.sh` before, run `sudo jetson/scripts/uninstall-permanent.sh` first; otherwise the service keeps starting the old binary.

To go back to the official 1.2.0:

```bash
wget https://github.com/rustdesk/rustdesk/releases/download/1.2.0/rustdesk-1.2.0-aarch64.deb
sudo apt install --allow-downgrades ./rustdesk-1.2.0-aarch64.deb
```

## What changed

| Change | Where | Notes | Disable with |
|---|---|---|---|
| **Hardware VP8** | `libs/scrap/src/common/jetson_vp8.rs` | `nvv4l2vp8enc`; falls back to libvpx on failure | `RUSTDESK_JETSON_VP8=0` |
| **Hardware H.264 / H.265** | `libs/scrap/src/common/jetson_h26x.rs`, `codec.rs` | `nvv4l2h264enc` / `nvv4l2h265enc`; H264 and H265 appear in the client's codec menu; bitrate changes apply at runtime; falls back to VP8 on failure | `RUSTDESK_JETSON_H26X=0` |
| **Pointer-move coalescing** | `src/server/connection.rs` | Only the newest of consecutive queued pointer moves is injected; buttons and wheel keep their order | `RUSTDESK_MOUSE_COALESCE=0` |
| **`--cm` executable override** | `src/platform/linux.rs` | `RUSTDESK_CM_EXE` points the UI-less binary from `build-release.sh` at the official 1.2.0 UI. Unset, as in the `.deb`, RustDesk uses its own UI | — |
| **`--cm` runs with the user's HOME** | `src/platform/linux.rs` | The connection manager is started with `sudo -H`; Ubuntu 18.04's sudo otherwise keeps `HOME=/root`, so it could not read the user's settings (such as the UI language) | — |
| **Animated cursors** | `src/platform/linux.rs` | Busy pointers, such as the arrow-and-spinner shown while an app starts, are read frame by frame from the cursor theme through libXcursor and animated on the client. XFixes reports them as a blank 1×1 image, which made the pointer vanish; if the theme lookup fails the previous shape is kept | — |

- Everything is behind the `scrap/jetson-vp8` cargo feature and only compiled on aarch64 Linux.
- The client needs no changes; verified with the stock Windows RustDesk 1.5.3 client.
- "Auto" still picks VP8; H264 / H265 must be selected in the client.

## Measured results

**Test machine:** Jetson Nano Developer Kit (Tegra210, 4 GB) · Ubuntu 18.04 · JetPack 4.6.6 (L4T R32.7.6) · GLIBC 2.27 · LAN · 1920×1080 desktop

| 1080p, 60 Hz animated workload | Official 1.2.0 | This fork (hardware VP8) |
|---|---:|---:|
| FPS | 20.6 | **28.0** |
| RustDesk `--server` CPU (100% = one core) | 120.8% | **41.2%** |
| Whole-machine CPU busy | 65.5% | **47.0%** |
| Click-to-display latency (median) | 114 ms | **81 ms** |

| Dragging a window by hand | Official 1.2.0 | This fork |
|---|---:|---:|
| Host pointer lagging behind the client cursor | keeps growing: 18 s behind after a 16 s drag | **10 ms** median |

- **Codecs:** H.264, H.265 and hardware VP8 measured back to back gave similar FPS (24.6 / 26.0 / 27.0) and the same CPU use; the differences are within single-run noise.
- **720p:** the official build already reaches 25.6 FPS, so hardware encoding only lowers CPU there (81.5% → 21.9%), not FPS.

Full numbers, method and raw logs: [jetson/docs/BENCHMARK.md](jetson/docs/BENCHMARK.md), [jetson/docs/FINAL_REPORT.md](jetson/docs/FINAL_REPORT.md), `jetson/logs/` (documents are in Traditional Chinese).

## Limitations

- Tested on **one** Jetson Nano; most figures come from a **single** 60-second run.
- The hardware path needs a width divisible by 8 and an even height (1920×1080, 1280×720, 1024×768 are fine; 1366×768 falls back to software encoding).
- The `.deb` has been installed only by upgrading over the official 1.2.0 on the test Nano; a fresh install on a clean system and a live remote session with it have not been tried yet. The figures above come from the earlier UI-less builds of the same code.
- The binary from `build-release.sh` has no UI and expects the official RustDesk 1.2.0 package to be installed (it provides the `--cm` UI and the systemd service). The `.deb` does not need it.
- The release profile has LTO off and `codegen-units=16`, unlike upstream, because of the 4 GB memory limit.
- On this machine the X server only exposes about half of the application's redraw rate to screen capture. That is a capture-side ceiling this fork does not improve.
- Not measured: end-to-end latency of H.264 / H.265, client decoding load, image quality comparison, long-session stability, power draw.
- Based on 1.2.0, so later upstream features and security fixes are missing. Newer official ARM64 packages do not load on GLIBC 2.27; see [jetson/docs/RESEARCH.md](jetson/docs/RESEARCH.md).

## Build

> [!IMPORTANT]
> Built natively on the Jetson Nano, and not a one-command build. A private toolchain has to be prepared first: Rust 1.72.1, vcpkg builds of libvpx / libyuv / libaom / opus, libclang 10, and a few dozen unpacked Ubuntu development packages. Steps are in [jetson/docs/BUILD.md](jetson/docs/BUILD.md), the package list in `jetson/build-debs.txt`.

With that toolchain, two builds are available:

| Script | Produces | Time on a Nano 4 GB |
|---|---|---|
| `build-deb.sh` | The installable `.deb` with the Flutter UI, as on the Releases page. Follows the official 1.2.0 CI (flutter-elinux at the same commit, Flutter 3.10.1, flutter_rust_bridge 1.75.3); the system packages it needs are listed at the top of the script | about 1.5 hours the first time |
| `build-release.sh` | Only the `rustdesk` binary, without UI, for quick tests with `switch-test.sh` | about an hour the first time, 7 minutes incremental |

```bash
git clone -b jetson-nano https://github.com/yeeN1234/Rustdesk-4-JetsonNano.git
cd Rustdesk-4-JetsonNano
bash jetson/scripts/build-deb.sh <toolchain-dir> [work-dir]   # produces <work-dir>/rustdesk-jetson-nano_*_arm64.deb
bash jetson/scripts/build-release.sh <toolchain-dir>          # produces target/release/rustdesk
```

<details>
<summary>Interface test for the H.264 / H.265 backend</summary>

```bash
cargo build --release -p scrap --example verify_h26x --features jetson-vp8,wayland
./target/release/examples/verify_h26x /tmp/out
```

</details>

## Try it and roll back

This section is for the UI-less binary from `build-release.sh`; the `.deb` is installed as in [Install](#install).

`jetson/scripts/switch-test.sh` copies the binary to `/run/rustdesk-test/` and starts it through a temporary systemd override.

- It does not touch `/usr/bin/rustdesk` or the existing configuration, so the ID, password, self-hosted server and key are kept.
- A reboot or `rollback-test.sh` returns to the official build.

```bash
sha256sum target/release/rustdesk
sudo jetson/scripts/switch-test.sh target/release/rustdesk <sha256-from-the-line-above>
sudo jetson/scripts/rollback-test.sh        # roll back
```

Details and the rollback drill are in [jetson/docs/ROLLBACK.md](jetson/docs/ROLLBACK.md).

### Install permanently

Once a build has been tried with `switch-test.sh`, `install-permanent.sh` makes it the one `rustdesk.service` starts at every boot. It still overwrites nothing from the official package: the binary goes to `/opt/rustdesk-jetson/`, and a systemd drop-in in `/etc/systemd/system/rustdesk.service.d/` points the service at a small launcher. The launcher checks the binary's SHA-256 on every start and runs the official binary instead if it is missing or changed.

```bash
sudo jetson/scripts/install-permanent.sh target/release/rustdesk <sha256>
sudo jetson/scripts/uninstall-permanent.sh  # back to the official binary
```

## Tuning

### Run compton with the xrender backend (recommended)

> [!TIP]
> This is a setting on the Jetson, not part of the RustDesk code, so cloning this fork does not apply it.

The stock LXDE desktop on JetPack starts the compositor as `compton --backend glx -b`. On the Nano the glx backend costs more than any codec choice gains; the xrender backend does not:

| 1080p, H.265 hardware, same session | glx (stock) | xrender | compton off |
|---|---:|---:|---:|
| FPS | 29.1 | **34.0** | about 34 |
| Whole-machine CPU busy | 48.5% | **37.4%** | 35.5% |
| Xorg CPU (100% = one core) | 44% | **35%** | 30% |
| compton CPU | 39% | **3%** | 0 |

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

<details>
<summary>Why not turn compton off, and how this was measured</summary>

Turning compton off entirely gives the same FPS, but then a window dragged across RustDesk's own connection-manager window leaves trails until you stop: without a compositor that window has to repaint the uncovered area itself and cannot keep up. With xrender the trails are gone.

xrender was measured twice with the same result; glx and off once each. The absence of trails, the latency and the tearing were judged by eye, not measured. The override file was checked across a reboot and re-login: compton came up with the xrender backend. Details: [jetson/docs/BENCHMARK.md](jetson/docs/BENCHMARK.md).

</details>

### Chinese text shows as boxes in the UI

> [!TIP]
> Also a system setting on the Jetson. The official RustDesk UI has this problem by itself; it is unrelated to this fork's changes.

On Linux, RustDesk's Flutter UI scans `/usr/share/fonts` for fonts itself instead of going through fontconfig, and it has no per-character fallback. It only uses Roboto, Ubuntu, Cantarell, DejaVu Sans, Liberation Sans and Arial, none of which has CJK glyphs, so Chinese text in the main window and the connection-manager window shows as boxes even with Noto Sans CJK installed. The engine and UI code of official 1.5.3 behave the same way.

The fix copies the installed Noto Sans CJK Traditional Chinese face under the family name "Cantarell" (JetPack's LXDE desktop has no real Cantarell installed). Latin text and digits still come from Ubuntu, which is earlier in the list; CJK text comes from this copy:

```bash
pip3 install --user fonttools
python3 jetson/scripts/make-cjk-font.py ~/rustdesk-cjk-font
sudo jetson/scripts/install-cjk-font.sh ~/rustdesk-cjk-font
```

Reopen the RustDesk main window, or reconnect so the connection-manager window restarts. Side effect: any other program that asks for the Cantarell font gets this CJK font. To remove it: `sudo rm -r /usr/share/fonts/opentype/rustdesk-cjk && sudo fc-cache -f`.

## Repository layout

| Path | Contents |
|---|---|
| `jetson/docs/` | Benchmark, build, rollback, research and acceptance report (Traditional Chinese) |
| `jetson/scripts/` | Build, switch / rollback, measurement and latency probes |
| `jetson/patches/` | The same changes as patch files for a clean official 1.2.0 tree (order: `jetson-vp8` → `jetson-h26x` → `mouse-coalesce` → `cm-home` → `cursor-anim`) |
| `jetson/logs/` | Raw measurement logs |
| `CHANGELOG.md`, `VERSION` | This fork's own changelog and version number (unrelated to upstream's 1.2.0) |

## Star History

[![Star History Chart](https://api.star-history.com/svg?repos=yeeN1234/Rustdesk-4-JetsonNano&type=Date)](https://star-history.com/#yeeN1234/Rustdesk-4-JetsonNano&Date)
