<div align="center">

# RustDesk for Jetson Nano

**用硬體加速，讓遠端操控 Jetson Nano 又順又省**<br>
Tegra 硬體 VP8／H.264／H.265 編碼 · 拖曳視窗不再越拖越慢

[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENCE)
[![Platform: Jetson Nano](https://img.shields.io/badge/platform-Jetson%20Nano-76B900?logo=nvidia&logoColor=white)](#實測結果)
[![JetPack 4.6.6](https://img.shields.io/badge/JetPack-4.6.6-76B900)](#實測結果)
[![Upstream: RustDesk 1.2.0](https://img.shields.io/badge/upstream-RustDesk%201.2.0-orange?logo=rust)](https://github.com/rustdesk/rustdesk/tree/1.2.0)
[![GitHub stars](https://img.shields.io/github/stars/yeeN1234/Rustdesk-4-JetsonNano?style=flat&logo=github)](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/stargazers)

[English](README.md) · **繁體中文**

</div>

## 重點

Jetson Nano、桌面 1920×1080、區網，與官方 1.2.0 比較：

| | 官方 1.2.0 | 本分支 | 變化 |
|---|---:|---:|---:|
| FPS（60 Hz 動態負載） | 20.6 | **28.0** | +36% |
| RustDesk `--server` CPU（一顆核心＝100%） | 120.8% | **41.2%** | −66% |
| 點擊到畫面反應（中位數） | 114 ms | **81 ms** | −29% |
| 拖曳視窗時被控端指標的落後 | 18 秒且持續累積 | **10 ms** | — |

> [!WARNING]
> **使用前請先看。** 只在一台 Jetson Nano 上測過，而且基底是 1.2.0，不含之後官方的安全修正。完整清單見[限制](#限制)。

> [!NOTE]
> 與 RustDesk 官方無關，官方不提供此分支的支援。授權同上游，為 AGPL-3.0（見 [LICENCE](LICENCE)）。基於 RustDesk 1.2.0（commit `b213fd09`）；官方原本的 README 請看[上游 1.2.0](https://github.com/rustdesk/rustdesk/blob/1.2.0/README.md)。

## 目錄

- [安裝](#安裝)
- [改了什麼](#改了什麼)
- [實測結果](#實測結果)
- [限制](#限制)
- [建置](#建置)
- [試用與回復](#試用與回復)
- [系統調校：compton 改用 xrender](#系統調校)
- [檔案結構](#檔案結構)

## 安裝

從[最新的 Release](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases/latest) 下載 `.deb`，用 apt 安裝。它是自帶介面的完整 RustDesk，不需要先裝其他東西。

```bash
wget https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases/download/v0.1.2/rustdesk-jetson-nano_1.2.0+jetson0.1.2_arm64.deb
sudo apt install ./rustdesk-jetson-nano_1.2.0+jetson0.1.2_arm64.deb
```

- 需要 JetPack 4.6.x 與 X11 桌面。硬體編碼用到的 `nvidia-l4t-gstreamer` 是 JetPack 內建的。
- 已裝官方 RustDesk 1.2.0 的話會直接升級，ID、密碼、自建伺服器與 Key 都沿用。
- 之前用過 `install-permanent.sh` 的話，請先執行 `sudo jetson/scripts/uninstall-permanent.sh`，否則服務仍會啟動舊的執行檔。

退回官方 1.2.0：

```bash
wget https://github.com/rustdesk/rustdesk/releases/download/1.2.0/rustdesk-1.2.0-aarch64.deb
sudo apt install --allow-downgrades ./rustdesk-1.2.0-aarch64.deb
```

## 改了什麼

| 項目 | 位置 | 說明 | 停用方式 |
|---|---|---|---|
| **硬體 VP8** | `libs/scrap/src/common/jetson_vp8.rs` | `nvv4l2vp8enc`；失敗時退回 libvpx | `RUSTDESK_JETSON_VP8=0` |
| **硬體 H.264／H.265** | `libs/scrap/src/common/jetson_h26x.rs`、`codec.rs` | `nvv4l2h264enc`／`nvv4l2h265enc`；客戶端選單會出現 H264、H265，可在執行中調碼率；失敗時退回 VP8 | `RUSTDESK_JETSON_H26X=0` |
| **滑鼠移動合併** | `src/server/connection.rs` | 佇列中連續的滑鼠移動只處理最新一筆，按鍵與滾輪順序不變 | `RUSTDESK_MOUSE_COALESCE=0` |
| **`--cm` 執行檔指定** | `src/platform/linux.rs` | `RUSTDESK_CM_EXE` 讓 `build-release.sh` 編出的無介面執行檔借用官方 1.2.0 的介面。未設定時（例如 `.deb`）使用自己的介面 | — |
| **`--cm` 使用使用者的 HOME** | `src/platform/linux.rs` | 連線管理視窗改以 `sudo -H` 啟動；Ubuntu 18.04 的 sudo 否則會沿用 `HOME=/root`，讀不到使用者的設定（例如介面語言） | — |
| **動畫游標** | `src/platform/linux.rs` | 忙碌游標（例如開程式時的箭頭加轉圈）改由 libXcursor 從游標主題逐格讀出，在客戶端照樣轉。XFixes 只回報一張 1×1 空白影像，原本會讓滑鼠消失；主題讀不到時保留前一個游標 | — |

- 全部以 `scrap/jetson-vp8` 這個 cargo feature 開啟，只在 aarch64 Linux 生效。
- 客戶端不需修改；已用 Windows 原版 RustDesk 1.5.3 連線驗證。
- 「自動」仍選 VP8，H264／H265 要在客戶端手動選。

## 實測結果

**測試機：** Jetson Nano Developer Kit（Tegra210、4 GB）· Ubuntu 18.04 · JetPack 4.6.6（L4T R32.7.6）· GLIBC 2.27 · 區網 · 桌面 1920×1080

| 指標（1080p、60 Hz 動態負載） | 官方 1.2.0 | 本分支（硬體 VP8） |
|---|---:|---:|
| FPS | 20.6 | **28.0** |
| RustDesk `--server` CPU（一顆核心＝100%） | 120.8% | **41.2%** |
| 整機 CPU 忙碌率 | 65.5% | **47.0%** |
| 點擊到畫面反應（中位數） | 114 ms | **81 ms** |

| 親手連續拖曳視窗 | 官方 1.2.0 | 本分支 |
|---|---:|---:|
| 被控端指標落後客戶端游標 | 持續累積，拖 16 秒後落後 18 秒 | 中位數 **10 ms** |

- **編碼格式：** H.264、H.265 與硬體 VP8 在同場對照下 FPS（24.6／26.0／27.0）與 CPU 相當，差距在單輪波動內。
- **720p：** 官方版本來就有 25.6 FPS，硬體編碼只降低 CPU（81.5% → 21.9%），不提高 FPS。

完整數據、方法與原始記錄：[jetson/docs/BENCHMARK.md](jetson/docs/BENCHMARK.md)、[jetson/docs/FINAL_REPORT.md](jetson/docs/FINAL_REPORT.md)、`jetson/logs/`。

## 限制

- 只在**一台** Jetson Nano 上測過；每組數據多為**單輪** 60 秒量測。
- 畫面寬度須為 8 的倍數、高度為偶數才走硬體（1920×1080、1280×720、1024×768 等可以；1366×768 會退回軟體編碼）。
- `.deb` 只在測試用的 Nano 上以覆蓋官方 1.2.0 的方式裝過；尚未在乾淨系統上全新安裝，也還沒用它實際遠端連線。上面的數據來自同一份程式碼、先前不含介面的版本。
- `build-release.sh` 編出的執行檔沒有介面，需要系統已安裝官方 RustDesk 1.2.0（提供 `--cm` 介面與 systemd 服務）；`.deb` 不需要。
- release 版關閉 LTO、`codegen-units=16`，與上游 profile 不同（4 GB 記憶體的限制）。
- 此機 X server 讀回畫面的更新率約為應用程式繪製率的一半，是擷取層上限，本分支沒有改善。
- 未量測：H.264／H.265 的端到端延遲、客戶端解碼負擔、畫質比較、長時間穩定度、功耗。
- 基底是 1.2.0，不含之後官方版本的功能與安全修正。官方較新的 ARM64 套件在 GLIBC 2.27 上無法載入，見 [jetson/docs/RESEARCH.md](jetson/docs/RESEARCH.md)。

## 建置

> [!IMPORTANT]
> 在 Jetson Nano 上原生編譯，不是一行指令就能完成。需要先準備私有工具鏈：Rust 1.72.1、vcpkg 的 libvpx／libyuv／libaom／opus、libclang 10、數十個 Ubuntu 開發套件的解包。步驟在 [jetson/docs/BUILD.md](jetson/docs/BUILD.md)，套件清單在 `jetson/build-debs.txt`。

有了工具鏈，可以編兩種：

| 腳本 | 產出 | 在 4 GB Nano 上的時間 |
|---|---|---|
| `build-deb.sh` | 含 Flutter 介面、可直接安裝的 `.deb`，即 Release 頁上那個。照官方 1.2.0 CI 的做法（同一個 flutter-elinux commit、Flutter 3.10.1、flutter_rust_bridge 1.75.3），需要的系統套件列在腳本開頭 | 第一次約 1.5 小時 |
| `build-release.sh` | 只有 `rustdesk` 執行檔、沒有介面，搭配 `switch-test.sh` 快速測試 | 第一次約一小時，增量約 7 分鐘 |

```bash
git clone -b jetson-nano https://github.com/yeeN1234/Rustdesk-4-JetsonNano.git
cd Rustdesk-4-JetsonNano
bash jetson/scripts/build-deb.sh <工具鏈目錄> [工作目錄]   # 產生 <工作目錄>/rustdesk-jetson-nano_*_arm64.deb
bash jetson/scripts/build-release.sh <工具鏈目錄>          # 產生 target/release/rustdesk
```

<details>
<summary>H.264／H.265 後端的介面測試</summary>

```bash
cargo build --release -p scrap --example verify_h26x --features jetson-vp8,wayland
./target/release/examples/verify_h26x /tmp/out
```

</details>

## 試用與回復

這一節是給 `build-release.sh` 編出的無介面執行檔用的；`.deb` 請照[安裝](#安裝)一節。

`jetson/scripts/switch-test.sh` 會把執行檔複製到 `/run/rustdesk-test/`，並以 systemd 暫時覆寫啟動。

- 不動 `/usr/bin/rustdesk` 與既有設定，ID、密碼、自建伺服器、Key 都沿用。
- 重開機或執行 `rollback-test.sh` 即回到官方版。

```bash
sha256sum target/release/rustdesk
sudo jetson/scripts/switch-test.sh target/release/rustdesk <上一行的 SHA-256>
sudo jetson/scripts/rollback-test.sh        # 回復
```

細節與回復演練記錄見 [jetson/docs/ROLLBACK.md](jetson/docs/ROLLBACK.md)。

### 永久安裝

用 `switch-test.sh` 試過沒問題後，`install-permanent.sh` 會讓 `rustdesk.service` 每次開機都啟動這個版本。它同樣不覆寫官方套件的任何檔案：執行檔放在 `/opt/rustdesk-jetson/`，另在 `/etc/systemd/system/rustdesk.service.d/` 加一個 drop-in，讓服務改跑一支小啟動器。啟動器每次啟動都核對執行檔的 SHA-256，檔案不見或被改過就改跑官方執行檔。

```bash
sudo jetson/scripts/install-permanent.sh target/release/rustdesk <sha256>
sudo jetson/scripts/uninstall-permanent.sh  # 回到官方執行檔
```

## 系統調校

### compton 改用 xrender 後端（建議）

> [!TIP]
> 這是 Jetson 上的系統設定，不屬於 RustDesk 程式，所以抓這個分支下來不會自動套用。

JetPack 預設的 LXDE 桌面以 `compton --backend glx -b` 啟動合成器；在 Nano 上 glx 後端拖慢的幅度比換編碼格式的差異還大，xrender 後端則不會：

| 1080p、H.265 硬體、同一條連線 | glx（預設） | xrender | 關閉 compton |
|---|---:|---:|---:|
| FPS | 29.1 | **34.0** | 約 34 |
| 整機 CPU 忙碌率 | 48.5% | **37.4%** | 35.5% |
| Xorg CPU（一顆核心＝100%） | 44% | **35%** | 30% |
| compton CPU | 39% | **3%** | 0 |

只對目前使用者改用 xrender、不動系統檔案的做法：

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

刪掉該檔後重新登入即可回到預設。

<details>
<summary>為什麼不直接關掉 compton、這組數據怎麼量的</summary>

完全關閉 compton 的 FPS 相同，但把其他視窗拖過 RustDesk 自己的連線管理視窗時，會留下殘影直到停手：沒有合成器時，被露出的區域要由那個視窗自己重畫，而它跟不上。改用 xrender 後殘影消失。

xrender 量了兩輪，結果相同；glx 與關閉各一輪。殘影消失、延遲與畫面撕裂是目視判斷，沒有量測。覆寫檔已經過重開機與重新登入驗證：compton 以 xrender 後端啟動。細節見 [jetson/docs/BENCHMARK.md](jetson/docs/BENCHMARK.md)。

</details>

### 介面中文顯示成方塊

> [!TIP]
> 這也是 Jetson 上的系統設定，官方 RustDesk 介面本身就有這個問題，與本分支的修改無關。

RustDesk 的 Flutter 介面在 Linux 上自己掃描 `/usr/share/fonts` 找字型，不經過 fontconfig，也沒有逐字改用其他字型的機制。它只依序使用 Roboto、Ubuntu、Cantarell、DejaVu Sans、Liberation Sans、Arial，這些都沒有中文字，所以就算裝了 Noto Sans CJK，主視窗與連線管理視窗的中文仍是方塊。官方 1.5.3 的引擎與介面程式也一樣。

做法是把已安裝的 Noto Sans CJK 繁中字型複製一份並改名為「Cantarell」（JetPack 的 LXDE 桌面沒有安裝真的 Cantarell）。英文與數字仍由排在前面的 Ubuntu 字型顯示，中文改由這份字型顯示：

```bash
pip3 install --user fonttools
python3 jetson/scripts/make-cjk-font.py ~/rustdesk-cjk-font
sudo jetson/scripts/install-cjk-font.sh ~/rustdesk-cjk-font
```

裝好後重新開啟 RustDesk 主視窗，或斷線重連讓連線管理視窗重開。副作用：其他程式若指定 Cantarell 字型，會拿到這份中文字型。移除：`sudo rm -r /usr/share/fonts/opentype/rustdesk-cjk && sudo fc-cache -f`。

## 檔案結構

| 路徑 | 內容 |
|---|---|
| `jetson/docs/` | 量測、建置、回復、研究與驗收報告 |
| `jetson/scripts/` | 建置、切換／回復、量測與延遲探針 |
| `jetson/patches/` | 同一批改動的補丁檔，可套在乾淨的官方 1.2.0 上（順序：`jetson-vp8` → `jetson-h26x` → `mouse-coalesce` → `cm-home` → `cursor-anim`） |
| `jetson/logs/` | 量測原始記錄 |
| `CHANGELOG.md`、`VERSION` | 本分支自己的修改紀錄與版本號（與上游的 1.2.0 無關） |

## 星星數變化

[![Star History Chart](https://api.star-history.com/svg?repos=yeeN1234/Rustdesk-4-JetsonNano&type=Date)](https://star-history.com/#yeeN1234/Rustdesk-4-JetsonNano&Date)
