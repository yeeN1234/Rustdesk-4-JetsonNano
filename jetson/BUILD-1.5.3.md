# 在 Jetson Nano 上建置（基底 RustDesk 1.5.3）

適用：Jetson Nano、L4T R32.7.x（Ubuntu 18.04、GLIBC 2.27）。官方 1.5.3 的 arm64 安裝包在這個系統上無法載入
`librustdesk.so`（`undefined symbol: fcntl64`），所以只重編這個函式庫，介面沿用官方安裝包裡的 Flutter 檔案。

只是要安裝的話不必自己編，直接用 Releases 頁面的 `.deb`。

## 需要的東西

- Rust 1.75
- vcpkg 的 libvpx、libyuv、libaom、opus（arm64-linux）
- 系統的 GStreamer 1.14 開發套件與 L4T 的 `nvv4l2*enc` 元件
- `src/bridge_generated.rs`、`src/bridge_generated.io.rs`：以 flutter_rust_bridge_codegen 1.80.1 從 `src/flutter_ffi.rs` 產生
- 官方 `rustdesk-1.5.3-aarch64.deb`（取其中的 Flutter 介面檔案與安裝腳本）

## 編譯

```bash
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build --release --locked --jobs 2 --lib --features flutter,unix-file-copy-paste,jetson
```

產物是 `target/release/liblibrustdesk.so`，用它取代官方安裝包解開後 `usr/share/rustdesk/lib/librustdesk.so`。

4 GB 記憶體的 Nano 請用 `--jobs 2`，編譯時關掉瀏覽器等其他程式：`--jobs 4` 加上桌面程式曾把記憶體與 2 GB
置換空間用滿，機器失去回應。`--jobs 2` 一次完整的主程式重編約 20 分鐘。LTO 關閉、`codegen-units=16`
與上游的 release 設定不同，也是為了記憶體。

## 打包 .deb

```bash
bash jetson/scripts/build-deb.sh rustdesk-1.5.3-aarch64.deb target/release/liblibrustdesk.so 1.5.3-nano.0.2.2 out/
```

腳本只換掉官方安裝包裡的 `librustdesk.so`、改寫 control（版本、說明、依賴），安裝腳本與 systemd 服務沿用官方。
依賴拿掉了 18.04 沒有的 `gstreamer1.0-pipewire`（只有 Wayland 擷取用得到）與程式沒有呼叫的 `curl`，
加上函式庫實際連結到的 GStreamer、PulseAudio、libXtst、libXcursor，在一般 L4T 映像上不必連網就能安裝。

## 執行期開關

- `RUSTDESK_JETSON_VP8=0`：VP8 改用 libvpx
- `RUSTDESK_JETSON_H26X=0`：不提供 H.264／H.265
- `RUSTDESK_MOUSE_COALESCE=0`：不合併滑鼠移動

以系統服務執行時，這些變數要加在服務的環境（例如 `systemctl edit rustdesk` 加 `Environment=...`）。

## 測試回退路徑

編譯時把 `jetson` 換成 `jetson-fault-test`，就能用環境變數讓硬體編碼故意失敗：

```bash
cargo build --release --locked --jobs 2 --lib --features flutter,unix-file-copy-paste,jetson-fault-test
RUSTDESK_JETSON_FAULT=h265:init  ...   # 建立 H.265 編碼器時失敗
RUSTDESK_JETSON_FAULT=h265:300   ...   # 第 300 張起編碼失敗
RUSTDESK_JETSON_FAULT=vp8:init   ...   # 也可用 vp8、h264
```

這個開關只供測試，發行版不包含。

2026-12-05 以 1.5.3-nano.0.2.1 在 Nano（1920×1080）上測過六種情境：H.265、H.264、VP8 各在建立時失敗、以及第 30 張起失敗。
結果都照設計：H.264／H.265 退到硬體 VP8，並且不再提供 H.264／H.265；硬體 VP8 建立時失敗改用 libvpx，編碼中失敗則之後的
編碼器都改用 libvpx。測試程式直接呼叫 `scrap::codec::Encoder`（編碼器層級），沒有經過客戶端連線。
