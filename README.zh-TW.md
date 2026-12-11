<div align="center">

# RustDesk for Jetson Nano

**讓官方 RustDesk 1.5.3 在 Jetson Nano 上跑起來，並用 Tegra 硬體編碼**<br>
一個 `.deb` 裝好 · 硬體 VP8／H.264／H.265 · 拖曳視窗不再越拖越慢

[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENCE)
[![Platform: Jetson Nano](https://img.shields.io/badge/platform-Jetson%20Nano-76B900?logo=nvidia&logoColor=white)](#實測結果)
[![L4T R32.7](https://img.shields.io/badge/L4T-R32.7%20(Ubuntu%2018.04)-76B900)](#實測結果)
[![Upstream: RustDesk 1.5.3](https://img.shields.io/badge/upstream-RustDesk%201.5.3-orange?logo=rust)](https://github.com/rustdesk/rustdesk/tree/1.5.3)
[![Release](https://img.shields.io/github/v/release/yeeN1234/Rustdesk-4-JetsonNano?include_prereleases)](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases)
[![GitHub stars](https://img.shields.io/github/stars/yeeN1234/Rustdesk-4-JetsonNano?style=flat&logo=github)](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/stargazers)

[English](README.md) · **繁體中文**

</div>

## 重點

- 官方 RustDesk 1.5.3 的 arm64 安裝包在 Jetson Nano（L4T R32.7、Ubuntu 18.04、GLIBC 2.27）上**無法使用**：
  依賴的 `gstreamer1.0-pipewire` 在 18.04 沒有，裝不起來；硬裝上去，`librustdesk.so` 也會因 `undefined symbol: fcntl64` 載入失敗。
- 本專案以 Nano 的系統版本重編 `librustdesk.so`、加上 Tegra 硬體編碼，介面沿用官方 1.5.3，打包成可直接安裝的 `.deb`。
- 1080p、60 Hz 動態負載下：

| 編碼（客戶端選擇） | 客戶端 FPS | RustDesk 程序 CPU（一顆核心＝100%） | 整機 CPU |
|---|---:|---:|---:|
| **H.265 硬體**（「自動」的選擇） | **28–30** | **42%** | 45% |
| **H.264 硬體** | **29** | **42%** | 45% |
| **VP8 硬體** | **28–29** | **42%** | 44–45% |
| VP9 軟體 | 6–7 | 96% | 52% |
| AV1 軟體 | 8–9 | 94% | 51% |

> [!WARNING]
> **使用前請先看。** 只在一台 Jetson Nano 上測過，完整清單見[限制](#限制)。

> [!NOTE]
> 與 RustDesk 官方無關，官方不提供此分支的支援。授權同上游，為 AGPL-3.0（見 [LICENCE](LICENCE)）。
> 基於 RustDesk 1.5.3；官方原本的 README 請看[上游 1.5.3](https://github.com/rustdesk/rustdesk/blob/1.5.3/README.md)。

## 目錄

- [安裝](#安裝)
- [改了什麼](#改了什麼)
- [實測結果](#實測結果)
- [限制](#限制)
- [從原始碼建置](#從原始碼建置)
- [系統調校](#系統調校)
- [檔案結構](#檔案結構)
- [版本號](#版本號)

## 安裝

到 [Releases](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases) 下載 `rustdesk-<版本>-jetson-arm64.deb`，在 Nano 上：

```bash
sha256sum rustdesk-1.5.3-nano.0.2.14-jetson-arm64.deb    # 與 Release 附的 SHA256SUMS 比對（可略過）
sudo apt install ./rustdesk-1.5.3-nano.0.2.14-jetson-arm64.deb
systemctl is-active rustdesk                            # 顯示 active 即安裝成功
```

- 檔名前的 `./` 不能省，否則 apt 會把它當成套件名稱去找。請用 `apt install`，不要用 `dpkg -i`。
- 套件名稱與官方相同（`rustdesk`），會取代已安裝的官方版本；ID、密碼、伺服器等設定保留。
- 安裝後 `rustdesk` 系統服務會啟用並啟動，開機自動執行。
- 依賴都是 L4T 映像內建的套件，離線也能安裝。
- 移除：`sudo apt remove rustdesk`（`purge` 會一併刪除 `/root/.config/rustdesk`）。
- 升級：下載新版 `.deb`，再執行一次同樣的 `apt install`。從 0.2.4 以前的版本升上來時會出現一行 `rm: cannot remove '/etc/systemd/system/rustdesk.service'`，是舊版自己的移除腳本印的，不影響結果；從 0.2.5 以後的版本升級不會出現。
- 沒有自動更新，新版要自己到 Releases 下載。RustDesk 內建的更新檢查對象是官方版本，不是本專案（在 Nano 上的行為未驗證）；官方的 arm64 安裝包在 Ubuntu 18.04 上無法使用，請勿從那裡更新。

> [!IMPORTANT]
> 用過本專案舊版（1.2.0 線）`install-permanent.sh` 的機器，先移除它留下的 systemd drop-in，否則服務仍會啟動舊執行檔：
> `sudo rm /etc/systemd/system/rustdesk.service.d/jetson.conf && sudo systemctl daemon-reload`

自建伺服器與固定密碼可在介面設定，或用命令列：

```bash
sudo rustdesk --option custom-rendezvous-server <你的伺服器>
sudo rustdesk --option key <伺服器公鑰>
sudo rustdesk --password <固定密碼>
```

0.2.1 跑這些指令會在使用者的設定目錄留下 root 擁有的檔案，升級後的處理見 [CHANGELOG](CHANGELOG.md) 的 0.2.2。

## 改了什麼

| 項目 | 位置 | 說明 | 停用方式 |
|---|---|---|---|
| **硬體 VP8／H.264／H.265** | `libs/scrap/src/common/jetson.rs`、`codec.rs`、`src/server/video_service.rs` | GStreamer 的 `nvv4l2vp8enc`／`nvv4l2h264enc`／`nvv4l2h265enc`。客戶端選單出現 H264、H265，「自動」選 H.265；連線中可切換、可調碼率 | `RUSTDESK_JETSON_VP8=0`、`RUSTDESK_JETSON_H26X=0` |
| **出錯時退回** | 同上 | H.264／H.265 建立或編碼失敗時改用硬體 VP8，並停止提供 H.264／H.265 到程序重啟；硬體 VP8 失敗時改用 libvpx | — |
| **滑鼠移動合併** | `src/server/connection.rs` | 佇列中連續的滑鼠移動只處理最新一筆，按鍵與滾輪順序不變。解決拖曳視窗時遠端指標越拖越落後 | `RUSTDESK_MOUSE_COALESCE=0` |
| **只讀得到一半的畫面（最多約 30 fps、打字後畫面慢一拍）** | `libs/scrap/src/x11/flipping.rs`、`repaint.rs`、`capturer.rs` | 在 Nano 的 GNOME 桌面上，OpenGL 用翻頁交換時，合成器每出兩張畫面，X 只讀得到其中一張：擷取只拿得到一半，單獨一次重畫（打一個字）可能要等下一次重畫才擷取得到。擷取畫面期間，經驅動的 NV-CONTROL 擴充把翻頁關掉（不需要 root、不改設定檔），結束後設回（服務重啟時也會；被強制結束的，由下一個 `--server` 啟動時設回），每張畫面都讀得到。設不成時才用 0.2.10、0.2.11 的補畫：合成器出一張後，改螢幕右下角一個像素讓它再出一張 | `RUSTDESK_X11_NO_FLIP=0`（改用補畫）、`RUSTDESK_X11_REPAINT_NUDGE=0`（不補畫） |
| **讀畫面與轉換、編碼重疊執行，且畫面有變才讀** | `libs/scrap/src/x11/ahead.rs`、`capturer.rs` | 向 X 讀一張畫面（1080p 約 10 ms）、轉色彩、等硬體編碼原本依序執行，每張約 31 ms；畫面沒變時每秒仍讀到 60 次（RustDesk 與 Xorg 合計約 0.8 顆核心，編碼器也跟著每秒編 25 張）。現在由另一個執行緒用自己的 X 連線，在 DAMAGE 擴充通知畫面有變時才讀，並和上一張的轉換、編碼同時進行；三塊共享記憶體輪流使用。閒置的桌面每秒約讀 4 次。發現有變化卻沒通知時，改回由擷取迴圈定時讀。改用上一列的補畫時不啟用 | `RUSTDESK_X11_CAPTURE_AHEAD=0` |
| **共享記憶體殘留** | `libs/scrap/src/x11/capturer.rs`、`ahead.rs` | 讀畫面用的共享記憶體只在正常結束時移除；`--server` 每次被強制結束或被換掉（重啟服務、升級、登出）就留下一塊到重開機，1080p 每塊 8 MB（0.2.13 是三塊）。現在 X 附掛之後立刻標記為待移除 | — |
| **動畫游標** | `src/platform/linux.rs` | 忙碌游標（開程式時的箭頭加轉圈）改由 libXcursor 從游標主題逐格讀出。XFixes 只回報 1×1 空白影像，原本會讓滑鼠消失 | — |
| **`--cm` 使用使用者的 HOME** | `src/platform/linux.rs` | 連線管理視窗改以 `sudo -H` 啟動；Ubuntu 18.04 的 sudo 否則沿用 `HOME=/root`，讀不到使用者設定（例如介面語言） | — |
| **`sudo rustdesk` 使用 root 的 HOME** | `src/platform/linux.rs`、`src/core_main.rs` | Ubuntu 18.04 的 sudo 沿用使用者的 HOME，`sudo rustdesk --option`／`--password` 原本會在使用者的設定目錄留下 root 擁有的檔案；使用者身分的 `--server` 讀不到，之後設定不再存檔、固定密碼被拒 | — |
| **`.deb` 依賴** | `jetson/scripts/build-deb.sh` | 只換掉官方安裝包的 `librustdesk.so`；拿掉 18.04 沒有的 `gstreamer1.0-pipewire` 與沒用到的 `curl` | — |

- 硬體編碼以 cargo feature `jetson` 開啟。沒有 L4T 的 GStreamer 編碼元件時自動改用軟體編碼。
- 停用開關主要供測試。以系統服務執行時要設在服務的環境（`sudo systemctl edit rustdesk`），這種用法本版尚未實測。
- 客戶端不需修改；以 Windows 官方 RustDesk 1.5.3 驗證。

## 實測結果

**測試機：** Jetson Nano（Tegra210、4 GB）· L4T R32.7.1 · Ubuntu 18.04（Unity 桌面）· 1920×1080 · 區網 · Windows 官方 1.5.3 客戶端

**方法：** 桌面跑 60 Hz 的動態負載（`jetson/scripts/desktop-workload.py`），以 tegrastats 取樣 100 秒（`jetson/scripts/measure.sh`）；客戶端 FPS 由畫質監測讀出。每種編碼量一輪。

| 編碼 | 伺服器每張編碼時間 | 客戶端 FPS | 程序 CPU | 整機 CPU | 頻寬 |
|---|---:|---:|---:|---:|---:|
| H.265 硬體 | 13.8 ms | 28–30 | 42.4% | 44.7% | 約 400 kB/s |
| H.264 硬體 | 13.3 ms | 29 | 42.4% | 45.0% | 約 450 kB/s |
| VP8 硬體 | 15.9 ms | 28–29 | 41.6–42.0% | 44.1–44.8% | 約 360–400 kB/s |
| VP9 軟體 | — | 6–7 | 95.5% | 51.7% | — |
| AV1 軟體 | — | 8–9 | 93.5% | 50.8% | 約 50 kB/s |

- **幀率受限於伺服器端，不是客戶端設定。** 上表以 0.2.0 量得。當時把客戶端自訂 FPS 調到 65，H.265 仍是 28–31 fps：擷取、轉換與等待硬體編碼（約 14 ms）串行執行，一輪約 33 ms。
- 之後的版本，同樣的負載在 GNOME 工作階段、客戶端自訂 FPS 60：0.2.11 以前，X 另外只讀得到合成器一半的畫面，每次執行是 20～29 fps；0.2.12 起每張都讀得到，31～33 fps；0.2.13 由另一個執行緒在編碼上一張的同時讀下一張，37～45 fps；0.2.14 改成 X 通知畫面有變才讀、不再定時讀，35～46 fps，五次中有三次在 44～46。現在的限制是主迴圈（每圈約 22 ms：轉換加等待編碼，約 45 fps），以及較慢的那幾次合成器交給 X 的不同畫面張數（每秒 37～48 張）。要超過 30 fps 需把客戶端的自訂 FPS 調高，CPU 與頻寬隨之增加（這個測試約 6 Mbit/s）。
- **功能：** 鍵盤逐字輸入（含所有 Shift 符號）、剪貼簿雙向（含中文）、檔案傳輸雙向（8 MB 隨機檔 sha256 相符）、連線中切換編碼、忙碌游標顯示都已實測。音訊服務有啟動並擷取，但沒有實際聽。
- 舊版（1.2.0 線）的量測與拖曳延遲數據在 [`jetson/archive-1.2.0/docs/BENCHMARK.md`](jetson/archive-1.2.0/docs/BENCHMARK.md)：與官方 1.2.0 相比 FPS 20.6 → 28.0、`--server` CPU 120.8% → 41.2%、拖曳時指標落後由 18 秒降到 10 ms。

## 限制

- 只在**一台** Jetson Nano 上測過；每組數據為**單輪**量測。
- 只適用 L4T R32（Ubuntu 18.04、X11）。不支援 Wayland 擷取（18.04 沒有所需的 PipeWire 套件）。
- 畫面寬度須為 8 的倍數、高度為偶數才走硬體（1920×1080、1280×720、1024×768 可以；1366×768 會改用軟體編碼）。
- 幀率受限於伺服器端，見上。
- 擷取畫面期間關掉 OpenGL 翻頁（見[改了什麼](#改了什麼)）只在 GNOME 工作階段、1080p 測過，Unity 工作階段、登入畫面、4K 與多螢幕沒有測；連線期間本機螢幕會不會撕裂也沒有確認。RustDesk 在連線中被強制結束時，翻頁會維持關閉到服務啟動下一個 `--server`；從 0.2.12 在連線中升級上來的那一次，會維持關閉到登出或重開機。改用補畫時，螢幕右下角有一個像素固定是接近黑色，GNOME「活動」總覽開著時補畫沒有作用。
- 由另一個執行緒在 X 通知有變時讀畫面（0.2.13、0.2.14）只在 GNOME 工作階段、1080p、硬體 H.265 測過，4K、登入畫面、Unity 工作階段與軟體編碼沒有測；沒通知的變化改回定時讀的那條路，測試中沒有觸發過。
- release 設定關閉 LTO、`codegen-units=16`，與上游不同（4 GB 記憶體的限制）。
- 系統服務：0.2.2 已實測 `.deb` 從 0.2.1 升級（不需下載套件）、服務啟用並執行、`--server` 與連線管理視窗以使用者身分和使用者的 HOME 啟動、`sudo rustdesk --option`／`--password` 設定成功。經服務以密碼連線後，H.264、H.265、VP8 都由硬體編碼，「自動」選 H.265；60 Hz 動態負載下 H.265 約 29 fps、每張約 14 ms，VP8 約 29 fps、約 16 ms，與以使用者身分直接執行時相同。上表其他數據與功能測試是以使用者身分直接執行量得。
- 未驗證：登入畫面（尚未登入桌面時）連線、重開機後自動連線、經客戶端連線時的硬體出錯回退（編碼器層級已測，見 [BUILD-1.5.3.md](jetson/BUILD-1.5.3.md#測試回退路徑)）；未量測：端到端延遲、客戶端解碼負擔、畫質比較、長時間穩定度、功耗。

## 從原始碼建置

在 Nano 上編譯 `librustdesk.so`，或在 x86_64 電腦上用 Docker 交叉編譯（`jetson/cross/`），再用 `jetson/scripts/build-deb.sh` 換進官方安裝包。步驟見 [jetson/BUILD-1.5.3.md](jetson/BUILD-1.5.3.md)。一次完整的主程式重編約 20 分鐘（`--jobs 2`）。

## 系統調校

以下是 Jetson 上的系統設定，不屬於 RustDesk 程式，安裝套件不會自動套用。數據來自 1.2.0 線的量測。

### compton 改用 xrender 後端

JetPack 預設的 LXDE 桌面以 `compton --backend glx -b` 啟動合成器；在 Nano 上 glx 後端拖慢的幅度比換編碼格式還大（1080p、H.265：glx 29.1 fps、xrender **34.0 fps**，整機 CPU 48.5% → 37.4%）。只對目前使用者改用 xrender：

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

刪掉該檔後重新登入即可回到預設。細節見 [`jetson/archive-1.2.0/docs/BENCHMARK.md`](jetson/archive-1.2.0/docs/BENCHMARK.md)。

### 介面中文顯示成方塊

RustDesk 的 Flutter 介面在 Linux 上只依序使用 Roboto、Ubuntu、Cantarell、DejaVu Sans 等字型，這些都沒有中文字，官方 1.5.3 也一樣。做法是把已安裝的 Noto Sans CJK 繁中字型複製一份並改名為「Cantarell」：

```bash
pip3 install --user fonttools
python3 jetson/scripts/make-cjk-font.py ~/rustdesk-cjk-font
sudo jetson/scripts/install-cjk-font.sh ~/rustdesk-cjk-font
```

副作用：其他程式若指定 Cantarell 字型，會拿到這份中文字型。移除：`sudo rm -r /usr/share/fonts/opentype/rustdesk-cjk && sudo fc-cache -f`。

## 檔案結構

| 路徑 | 內容 |
|---|---|
| `libs/scrap/src/common/jetson.rs` | Tegra 硬體編碼 |
| `jetson/BUILD-1.5.3.md` | 建置、打包與回退測試 |
| `jetson/scripts/` | 打包（`build-deb.sh`）、量測、中文字型 |
| `jetson/archive-1.2.0/` | 舊版（1.2.0 線、0.1.x）的文件、補丁、腳本與量測記錄 |
| `CHANGELOG.md`、`VERSION` | 本專案的修改紀錄與版本號 |

## 版本號

`官方版本-nano.自己的版本`，例如 `1.5.3-nano.0.2.14`：前段跟著官方 RustDesk，後段是本專案的「大版本.新功能.修正」，換官方基底時不歸零。程式內建的版本號維持官方的 1.5.3（連線協商用）。舊版 1.2.0 線為 `0.1.x`，可從 tag `v0.1.0`～`v0.1.2` 取得，安裝包在 Release [`v0.1.2`](https://github.com/yeeN1234/Rustdesk-4-JetsonNano/releases/tag/v0.1.2)。

## 星星數變化

[![Star History Chart](https://api.star-history.com/svg?repos=yeeN1234/Rustdesk-4-JetsonNano&type=Date)](https://star-history.com/#yeeN1234/Rustdesk-4-JetsonNano&Date)
