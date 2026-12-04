# RustDesk for Jetson Nano（非官方修改版）

這是 [RustDesk](https://github.com/rustdesk/rustdesk) 1.2.0（commit `b213fd09`）的非官方修改分支，讓 **Jetson Nano 當被控端**時使用 Tegra 硬體編碼器，並修掉拖曳時滑鼠事件排隊的問題。與 RustDesk 官方無關，官方不提供此分支的支援。授權同上游，為 AGPL-3.0（見根目錄 `LICENCE`）。

Unofficial fork of RustDesk 1.2.0 for the Jetson Nano as the controlled side: Tegra hardware VP8 / H.264 / H.265 encoding and pointer-move coalescing. Not affiliated with or supported by RustDesk. AGPL-3.0, same as upstream. Documentation is in Traditional Chinese.

## 改了什麼

| 項目 | 位置 | 說明 |
|---|---|---|
| 硬體 VP8 | `libs/scrap/src/common/jetson_vp8.rs` | `nvv4l2vp8enc`；失敗時退回 libvpx。`RUSTDESK_JETSON_VP8=0` 停用 |
| 硬體 H.264／H.265 | `libs/scrap/src/common/jetson_h26x.rs`、`codec.rs` | `nvv4l2h264enc`／`nvv4l2h265enc`；客戶端選單會出現 H264、H265，可在執行中調碼率；失敗時退回 VP8。`RUSTDESK_JETSON_H26X=0` 停用 |
| 滑鼠移動合併 | `src/server/connection.rs` | 佇列中連續的滑鼠移動只處理最新一筆，按鍵與滾輪順序不變。`RUSTDESK_MOUSE_COALESCE=0` 停用 |
| `--cm` 執行檔指定 | `src/platform/linux.rs` | `RUSTDESK_CM_EXE` 指向官方 1.2.0 執行檔，因為本建置不含 Flutter／Sciter 介面 |

全部以 `scrap/jetson-vp8` 這個 cargo feature 開啟，只在 aarch64 Linux 生效。客戶端不需修改；已用 Windows 原版 RustDesk 1.5.3 連線驗證。「自動」仍選 VP8，H264／H265 要在客戶端手動選。

## 實測結果

測試機：Jetson Nano Developer Kit（Tegra210、4 GB）、Ubuntu 18.04、JetPack 4.6.6（L4T R32.7.6）、GLIBC 2.27；區網；桌面 1920×1080。

| 指標（1080p、60 Hz 動態負載） | 官方 1.2.0 | 本分支（硬體 VP8） |
|---|---:|---:|
| FPS | 20.6 | 28.0 |
| RustDesk `--server` CPU（一顆核心＝100%） | 120.8% | 41.2% |
| 整機 CPU 忙碌率 | 65.5% | 47.0% |
| 點擊到畫面反應（中位數） | 114 ms | 81 ms |

| 親手連續拖曳視窗 | 官方 1.2.0 | 本分支 |
|---|---:|---:|
| 被控端指標落後客戶端游標 | 持續累積，拖 16 秒後落後 18 秒 | 中位數 10 ms |

H.264、H.265 與硬體 VP8 在同場對照下 FPS（24.6／26.0／27.0）與 CPU 相當，差距在單輪波動內。720p 下官方版本來就有 25.6 FPS，硬體編碼只降低 CPU（81.5% → 21.9%），不提高 FPS。

完整數據、方法與原始記錄：[docs/BENCHMARK.md](docs/BENCHMARK.md)、[docs/FINAL_REPORT.md](docs/FINAL_REPORT.md)、`logs/`。

## 限制（請先看）

- 只在**一台** Jetson Nano 上測過；每組數據多為**單輪** 60 秒量測。
- 以 `/run` 下的暫時覆寫部署測試，**尚未做永久安裝與重開機驗證**。
- 畫面寬度須為 8 的倍數、高度為偶數才走硬體（1920×1080、1280×720、1024×768 等可以；1366×768 會退回軟體編碼）。
- 為非 Flutter 建置，需要系統已安裝官方 RustDesk 1.2.0（提供 `--cm` 介面與 systemd 服務）。
- release 版關閉 LTO、`codegen-units=16`，與上游 profile 不同（4 GB 記憶體的限制）。
- 此機 X server 讀回畫面的更新率約為應用程式繪製率的一半，是擷取層上限，本分支沒有改善。
- 未量測：H.264／H.265 的端到端延遲、客戶端解碼負擔、畫質比較、長時間穩定度、功耗。
- 基底是 1.2.0，不含之後官方版本的功能與安全修正。官方較新的 ARM64 套件在 GLIBC 2.27 上無法載入，見 [docs/RESEARCH.md](docs/RESEARCH.md)。

## 建置

在 Jetson Nano 上原生編譯。不是一行指令就能完成：需要先準備私有工具鏈（Rust 1.72.1、vcpkg 的 libvpx／libyuv／libaom／opus、libclang 10、數十個 Ubuntu 開發套件的解包），步驟在 [docs/BUILD.md](docs/BUILD.md)，套件清單在 `build-debs.txt`。第一次完整編譯約一小時，之後增量編譯約 7 分鐘。

```bash
git clone -b jetson-nano https://github.com/yeeN1234/rustdesk-jetson-nano.git
cd rustdesk-jetson-nano
bash jetson/scripts/build-release.sh <工具鏈目錄>     # 產生 target/release/rustdesk
```

介面測試（需放在 `libs/scrap/examples/`，本分支已放好）：

```bash
cargo build --release -p scrap --example verify_h26x --features jetson-vp8,wayland
./target/release/examples/verify_h26x /tmp/out
```

## 試用與回復

`jetson/scripts/switch-test.sh` 會把執行檔複製到 `/run/rustdesk-test/` 並以 systemd 暫時覆寫啟動，不動 `/usr/bin/rustdesk` 與既有設定（ID、密碼、自建伺服器、Key 都沿用）。重開機或執行 `rollback-test.sh` 即回到官方版。

```bash
sha256sum target/release/rustdesk
sudo jetson/scripts/switch-test.sh target/release/rustdesk <上一行的 SHA-256>
sudo jetson/scripts/rollback-test.sh        # 回復
```

細節與回復演練記錄見 [docs/ROLLBACK.md](docs/ROLLBACK.md)。

## 目錄

- `docs/`：量測、建置、回復、研究與驗收報告
- `scripts/`：建置、切換／回復、量測與延遲探針
- `patches/`：同一批改動的補丁檔，可套在乾淨的官方 1.2.0 上（順序：`jetson-vp8` → `jetson-h26x` → `mouse-coalesce`）
- `logs/`：量測原始記錄
- 根目錄 `CHANGELOG.md`、`VERSION`：本分支的修改紀錄與版本號
