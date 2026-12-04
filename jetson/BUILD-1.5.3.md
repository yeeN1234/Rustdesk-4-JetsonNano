# 在 Jetson Nano 上建置（基底 RustDesk 1.5.3）

適用：Jetson Nano、L4T R32.7.x（Ubuntu 18.04、GLIBC 2.27）。官方 1.5.3 的 arm64 安裝包在這個系統上無法載入
`librustdesk.so`（`undefined symbol: fcntl64`），所以只重編這個函式庫，介面沿用官方安裝包裡的 Flutter 檔案。

## 需要的東西

- Rust 1.75
- vcpkg 的 libvpx、libyuv、libaom、opus（arm64-linux）
- 系統的 GStreamer 1.14 開發套件與 L4T 的 `nvv4l2*enc` 元件
- `src/bridge_generated.rs`、`src/bridge_generated.io.rs`：以 flutter_rust_bridge_codegen 1.80.1 從 `src/flutter_ffi.rs` 產生
- 官方 `rustdesk-1.5.3-aarch64.deb`（取其中的 Flutter 介面檔案）

## 編譯

```bash
cargo build --release --locked --jobs 2 --lib --features flutter,unix-file-copy-paste,jetson
```

產物是 `target/release/liblibrustdesk.so`，用它取代官方安裝包解開後 `usr/share/rustdesk/lib/librustdesk.so`。

4 GB 記憶體的 Nano 請用 `--jobs 2`，編譯時關掉瀏覽器等其他程式：`--jobs 4` 加上桌面程式曾把記憶體與 2 GB
置換空間用滿，機器失去回應。`--jobs 2` 一次完整的主程式重編約 20 分鐘。

## 執行期開關

- `RUSTDESK_JETSON_VP8=0`：VP8 改用 libvpx
- `RUSTDESK_JETSON_H26X=0`：不提供 H.264／H.265
- `RUSTDESK_MOUSE_COALESCE=0`：不合併滑鼠移動
