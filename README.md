<div align="center">

# RustDesk for Jetson Nano

**Official RustDesk 1.5.3, running on the Jetson Nano with Tegra hardware encoding**<br>
One `.deb` to install · hardware VP8 / H.264 / H.265 · no more pointer lag while dragging

[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENCE)
[![Platform: Jetson Nano](https://img.shields.io/badge/platform-Jetson%20Nano-76B900?logo=nvidia&logoColor=white)](#measured-results)
[![L4T R32.7](https://img.shields.io/badge/L4T-R32.7%20(Ubuntu%2018.04)-76B900)](#measured-results)
[![Upstream: RustDesk 1.5.3](https://img.shields.io/badge/upstream-RustDesk%201.5.3-orange?logo=rust)](https://github.com/rustdesk/rustdesk/tree/1.5.3)
[![Release](https://img.shields.io/github/v/release/yeeN1234/Rustdesk-4-JetsonNano?include_prereleases)](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases)
[![GitHub stars](https://img.shields.io/github/stars/yeeN1234/Rustdesk-4-JetsonNano?style=flat&logo=github)](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/stargazers)

**English** · [繁體中文](README.zh-TW.md)

</div>

## Highlights

- The official RustDesk 1.5.3 arm64 package **does not work** on the Jetson Nano (L4T R32.7, Ubuntu 18.04, GLIBC 2.27):
  it depends on `gstreamer1.0-pipewire`, which 18.04 does not have, and even when forced in, `librustdesk.so` fails to load with `undefined symbol: fcntl64`.
- This project rebuilds `librustdesk.so` for the Nano's system (Ubuntu 18.04), adds Tegra hardware encoding, keeps the official 1.5.3 user interface, and ships it as an installable `.deb`.
- 1080p with a 60 Hz animated workload:

| Codec (chosen in the client) | Client FPS | RustDesk process CPU (100% = one core) | Host CPU |
|---|---:|---:|---:|
| **H.265 hardware** (picked by "Auto") | **28–30** | **42%** | 45% |
| **H.264 hardware** | **29** | **42%** | 45% |
| **VP8 hardware** | **28–29** | **42%** | 44–45% |
| VP9 software | 6–7 | 96% | 52% |
| AV1 software | 8–9 | 94% | 51% |

> [!WARNING]
> **Read before using it.** Tested on a single Jetson Nano. Full list: [Limitations](#limitations).

> [!NOTE]
> Not affiliated with or supported by RustDesk. Licensed under AGPL-3.0, same as upstream (see [LICENCE](LICENCE)).
> Based on RustDesk 1.5.3; for the original README, see [upstream at 1.5.3](https://github.com/rustdesk/rustdesk/blob/1.5.3/README.md).

## Contents

- [Install](#install)
- [What changed](#what-changed)
- [Measured results](#measured-results)
- [Limitations](#limitations)
- [Build from source](#build-from-source)
- [Tuning](#tuning)
- [Repository layout](#repository-layout)
- [Versioning](#versioning)

## Install

Download `rustdesk-<version>-jetson-arm64.deb` from [Releases](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases), then on the Nano:

```bash
sha256sum rustdesk-1.5.3-nano.0.2.14-jetson-arm64.deb    # compare with SHA256SUMS from the release (optional)
sudo apt install ./rustdesk-1.5.3-nano.0.2.14-jetson-arm64.deb
systemctl is-active rustdesk                            # prints "active" when the install worked
```

- Keep the `./` in front of the file name, or apt looks for a package of that name. Use `apt install`, not `dpkg -i`.
- The package is named `rustdesk`, like the official one, and replaces it; your ID, password and server settings are kept.
- The `rustdesk` system service is enabled and started, so it runs at every boot.
- All dependencies ship with the stock L4T image, so it installs offline.
- Remove with `sudo apt remove rustdesk` (`purge` also deletes `/root/.config/rustdesk`).
- To upgrade, download the new `.deb` and run the same `apt install` again. Upgrading from 0.2.4 or older prints one line, `rm: cannot remove '/etc/systemd/system/rustdesk.service'`, from the old version's own removal script; it does not affect the result, and upgrades from 0.2.5 or later do not print it.
- There is no automatic update; get new versions from Releases. RustDesk's built-in update check looks at official releases, not this project (its behaviour on the Nano is untested), and the official arm64 package does not work on Ubuntu 18.04, so do not update from there.

> [!IMPORTANT]
> If you used `install-permanent.sh` from this project's old 1.2.0 line, remove its systemd drop-in first, or the service keeps starting the old binary:
> `sudo rm /etc/systemd/system/rustdesk.service.d/jetson.conf && sudo systemctl daemon-reload`

A self-hosted server and a permanent password can be set in the UI or from the command line:

```bash
sudo rustdesk --option custom-rendezvous-server <your-server>
sudo rustdesk --option key <server-public-key>
sudo rustdesk --password <permanent-password>
```

With 0.2.1 these commands left root-owned files in the user's config directory; see 0.2.2 in the [CHANGELOG](CHANGELOG.md) for what to do after upgrading.

## What changed

| Change | Where | Notes | Disable with |
|---|---|---|---|
| **Hardware VP8 / H.264 / H.265** | `libs/scrap/src/common/jetson.rs`, `codec.rs`, `src/server/video_service.rs` | GStreamer `nvv4l2vp8enc` / `nvv4l2h264enc` / `nvv4l2h265enc`. H264 and H265 appear in the client's codec menu and "Auto" picks H.265; codecs can be switched and bitrate changed during a session | `RUSTDESK_JETSON_VP8=0`, `RUSTDESK_JETSON_H26X=0` |
| **Fallback on errors** | same | If H.264 / H.265 fails to start or encode, hardware VP8 takes over and H.264 / H.265 are no longer offered until the process restarts; if hardware VP8 fails, libvpx takes over | — |
| **Pointer-move coalescing** | `src/server/connection.rs` | Only the newest of consecutive queued pointer moves is injected; buttons and wheel keep their order. Fixes the remote pointer falling further and further behind while dragging a window | `RUSTDESK_MOUSE_COALESCE=0` |
| **Only half of the frames readable (about 30 fps at best, typed characters showing up late)** | `libs/scrap/src/x11/flipping.rs`, `repaint.rs`, `capturer.rs` | On the Nano's GNOME desktop, while OpenGL swaps by flipping, X returns only every second frame the compositor presents: a capturer gets half of them, and a single repaint (one typed character) could stay invisible until something else repainted. While the screen is captured, flipping is turned off through the driver's NV-CONTROL extension (no root, no configuration file) and turned back on afterwards (also when the service restarts; after a kill, when the next `--server` starts), so every frame can be read. Where that cannot be set, the fallback of 0.2.10 and 0.2.11 runs: after a presented frame one pixel in the bottom-right corner is changed so the compositor presents again | `RUSTDESK_X11_NO_FLIP=0` (use the fallback), `RUSTDESK_X11_REPAINT_NUDGE=0` (no fallback) |
| **Reading the screen overlaps converting and encoding, and happens only when it changed** | `libs/scrap/src/x11/ahead.rs`, `capturer.rs` | Reading a picture from X (about 10 ms at 1080p), converting it and waiting for the hardware encoder ran one after the other, about 31 ms a frame, and an unchanged screen was still read up to 60 times a second (about 0.8 of a core between RustDesk and Xorg, with the encoder running at 25 fps). A second thread with an X connection of its own now reads the screen when the DAMAGE extension reports a change, while the previous picture is converted and encoded; three shared memory segments take turns. An idle desktop is read about four times a second. If changes turn up that were not reported, the reads are timed by the capture loop instead. Not used together with the repaint fallback above | `RUSTDESK_X11_CAPTURE_AHEAD=0` |
| **Shared memory left behind** | `libs/scrap/src/x11/capturer.rs`, `ahead.rs` | The shared memory segment the screen is read into was only removed on a clean exit; every `--server` that was killed or replaced (service restart, upgrade, logout) left it behind until reboot, 8 MB at 1080p (three of them with 0.2.13). It is now marked for removal as soon as X has attached it | — |
| **Animated cursors** | `src/platform/linux.rs` | Busy pointers (the arrow-and-spinner shown while an app starts) are read frame by frame from the cursor theme through libXcursor. XFixes reports them as a blank 1×1 image, which made the pointer vanish | — |
| **`--cm` runs with the user's HOME** | `src/platform/linux.rs` | The connection manager is started with `sudo -H`; Ubuntu 18.04's sudo otherwise keeps `HOME=/root`, so it could not read the user's settings (such as the UI language) | — |
| **`sudo rustdesk` uses root's HOME** | `src/platform/linux.rs`, `src/core_main.rs` | Ubuntu 18.04's sudo keeps the user's HOME, so `sudo rustdesk --option` / `--password` used to leave root-owned files in the user's config directory; the `--server` running as the user could not read them, stopped saving settings and rejected the permanent password | — |
| **`.deb` dependencies** | `jetson/scripts/build-deb.sh` | Only `librustdesk.so` of the official package is replaced; `gstreamer1.0-pipewire` (missing on 18.04) and the unused `curl` are dropped | — |

- Hardware encoding is behind the `jetson` cargo feature. Without the L4T GStreamer encoders it falls back to software encoding.
- The disable switches are mainly for testing. For the system service they have to be set in the service environment (`sudo systemctl edit rustdesk`); that has not been tested with this version.
- The client needs no changes; verified with the official Windows RustDesk 1.5.3 client.

## Measured results

**Test machine:** Jetson Nano (Tegra210, 4 GB) · L4T R32.7.1 · Ubuntu 18.04 (Unity desktop) · 1920×1080 · LAN · official Windows 1.5.3 client

**Method:** a 60 Hz animated workload on the desktop (`jetson/scripts/desktop-workload.py`), sampled with tegrastats for 100 s (`jetson/scripts/measure.sh`); client FPS read from the quality monitor. One run per codec.

| Codec | Server encode time per frame | Client FPS | Process CPU | Host CPU | Bandwidth |
|---|---:|---:|---:|---:|---:|
| H.265 hardware | 13.8 ms | 28–30 | 42.4% | 44.7% | ~400 kB/s |
| H.264 hardware | 13.3 ms | 29 | 42.4% | 45.0% | ~450 kB/s |
| VP8 hardware | 15.9 ms | 28–29 | 41.6–42.0% | 44.1–44.8% | ~360–400 kB/s |
| VP9 software | — | 6–7 | 95.5% | 51.7% | — |
| AV1 software | — | 8–9 | 93.5% | 50.8% | ~50 kB/s |

- **The frame rate is limited on the server, not by a client setting.** The table above was measured with 0.2.0. With the client's custom FPS raised to 65, H.265 still ran at 28–31 fps then: capture, conversion and waiting for the hardware encoder (~14 ms) ran one after another, about 33 ms per frame.
- Later versions, same workload in a GNOME session with the client's custom FPS at 60: up to 0.2.11, X also returned only every second frame the compositor presented, 20–29 fps from run to run; 0.2.12 made every frame readable, 31–33 fps; 0.2.13 reads the screen on a second thread while the previous picture is encoded, 37–45 fps; 0.2.14 reads it when X reports a change instead of on a timer, 35–46 fps, with three of five runs at 44–46. What limits it now is the main loop (about 22 ms: conversion plus waiting for the encoder, about 45 fps) and, in the slower runs, the number of different pictures the compositor gives X (37–48 a second). Frame rates above 30 need the client's custom FPS raised, and cost CPU and bandwidth accordingly (about 6 Mbit/s in this test).
- **Features tested by hand:** keyboard input character by character (all shifted symbols), clipboard both ways (including Chinese text), file transfer both ways (8 MB random files, sha256 match), switching codecs during a session, busy-cursor display. The audio service starts and captures, but nobody listened to it.
- Measurements and drag-latency data of the old 1.2.0 line are in [`jetson/archive-1.2.0/docs/BENCHMARK.md`](jetson/archive-1.2.0/docs/BENCHMARK.md): against official 1.2.0, FPS 20.6 → 28.0, `--server` CPU 120.8% → 41.2%, pointer lag while dragging 18 s → 10 ms.

## Limitations

- Tested on **one** Jetson Nano; every figure is a **single** run.
- L4T R32 (Ubuntu 18.04, X11) only. No Wayland capture (18.04 lacks the PipeWire packages it needs).
- Hardware encoding needs a width that is a multiple of 8 and an even height (1920×1080, 1280×720, 1024×768 work; 1366×768 falls back to software).
- The server-side limit of the frame rate, see above.
- Turning OpenGL flipping off while the screen is captured (see [What changed](#what-changed)) is tested in a GNOME session at 1080p only, not in a Unity session, at the login screen, at 4K or with several monitors; whether the locally attached monitor shows tearing during a session has not been checked. If RustDesk is killed during a session, flipping stays off until the service has started the next `--server`; after upgrading from 0.2.12 during a session it stays off until logout or reboot, once. Where the fallback runs instead, one pixel in the bottom-right corner stays close to black, and it has no effect while the GNOME Activities overview is open.
- Reading the screen on a second thread when X reports a change (0.2.13, 0.2.14) is tested in a GNOME session at 1080p with hardware H.265 only, not at 4K, at the login screen, in a Unity session or with the software codecs; the timed fallback for unreported changes was not triggered in testing.
- The release profile disables LTO and uses `codegen-units=16`, unlike upstream (4 GB of memory).
- System service: with 0.2.2 it is tested that the `.deb` upgrades from 0.2.1 without downloads, that the service is enabled and runs, that `--server` and the connection manager start as the desktop user with the user's HOME, and that `sudo rustdesk --option` / `--password` work. In a password-authorized session through the service, H.264, H.265 and VP8 are all hardware-encoded and "Auto" picks H.265; under the 60 Hz workload H.265 runs at about 29 fps with ~14 ms per frame and VP8 at about 29 fps with ~16 ms, the same as when run directly as the desktop user. The other figures and feature tests above come from running it directly as the desktop user.
- Not verified: connecting at the login screen (before anyone logs in), reconnecting after a reboot, hardware-failure fallback during a client session (tested at the encoder level, see [BUILD-1.5.3.md](jetson/BUILD-1.5.3.md)). Not measured: end-to-end latency, client decoding load, image quality, long-term stability, power.

## Build from source

Build `librustdesk.so` on the Nano, or cross-compile it on an x86_64 PC with Docker (`jetson/cross/`), then swap it into the official package with `jetson/scripts/build-deb.sh`. Steps (in Chinese) are in [jetson/BUILD-1.5.3.md](jetson/BUILD-1.5.3.md). A full rebuild of the main crate takes about 20 minutes with `--jobs 2`.

## Tuning

These are system settings on the Jetson, not part of RustDesk, so installing the package does not apply them. The figures come from the 1.2.0 line.

### Switch compton to the xrender backend

JetPack's LXDE desktop starts the compositor as `compton --backend glx -b`; on the Nano the glx backend costs more than the choice of codec (1080p, H.265: glx 29.1 fps, xrender **34.0 fps**, host CPU 48.5% → 37.4%). To use xrender for the current user only:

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

Delete that file and log in again to go back. Details: [`jetson/archive-1.2.0/docs/BENCHMARK.md`](jetson/archive-1.2.0/docs/BENCHMARK.md).

### Chinese text shows as boxes in the UI

RustDesk's Flutter UI on Linux only tries Roboto, Ubuntu, Cantarell, DejaVu Sans and a few others, none of which has CJK glyphs; official 1.5.3 behaves the same. The workaround copies the installed Noto Sans CJK TC font under the name "Cantarell":

```bash
pip3 install --user fonttools
python3 jetson/scripts/make-cjk-font.py ~/rustdesk-cjk-font
sudo jetson/scripts/install-cjk-font.sh ~/rustdesk-cjk-font
```

Side effect: other programs that ask for Cantarell get this font. Undo with `sudo rm -r /usr/share/fonts/opentype/rustdesk-cjk && sudo fc-cache -f`.

## Repository layout

| Path | Contents |
|---|---|
| `libs/scrap/src/common/jetson.rs` | Tegra hardware encoding |
| `jetson/BUILD-1.5.3.md` | Build, packaging and fallback testing |
| `jetson/scripts/` | Packaging (`build-deb.sh`), measurement, CJK font |
| `jetson/archive-1.2.0/` | Documents, patches, scripts and logs of the old 1.2.0 line (0.1.x) |
| `CHANGELOG.md`, `VERSION` | This project's change log and version |

## Versioning

`<upstream version>-nano.<own version>`, for example `1.5.3-nano.0.2.14`: the first part follows official RustDesk, the second is this project's major.feature.fix, which does not restart when the upstream base changes. The version built into the program stays at the official 1.5.3, which peers use during negotiation. The old 1.2.0 line is `0.1.x`, available from tags `v0.1.0`–`v0.1.2`; its package is in release [`v0.1.2`](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases/tag/v0.1.2).

## Star history

[![Star History Chart](https://api.star-history.com/svg?repos=yeeN1234/Rustdesk-4-JetsonNano&type=Date)](https://star-history.com/#yeeN1234/Rustdesk-4-JetsonNano&Date)
