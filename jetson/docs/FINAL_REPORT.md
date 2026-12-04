# Jetson Nano RustDesk 硬體編碼：驗收報告

量測日期 2026-12-03。Jetson Nano Developer Kit（Tegra210、4 GB、L4T R32.7.6、GLIBC 2.27），Windows 客戶端為原版 RustDesk 1.5.3+71。詳細數據見 BENCHMARK.md，回復流程見 ROLLBACK.md，建置見 BUILD.md。

## 結論

自訂版在真實 Windows 連線中確實使用 Tegra 硬體 VP8 編碼，RustDesk --server 程序的 CPU 用量在 720p 動態負載下由單核 81.5% 降到 21.9%（−73%）。FPS 沒有提升：原版 25.6、自訂版 23.9，兩者都超過 20 FPS。整機 CPU 忙碌率只降 15.6%，未達 30%。1080p（使用者實際解析度）下效果較明顯：FPS 由 20.6 升到 28.0，--server 由單核 120.8% 降到 41.2%（−66%），整機忙碌由 65.5% 降到 47.0%（−28%），點擊全程延遲中位數由 114 ms 降到 81 ms；每版僅一輪。2026-12-04 加入滑鼠移動合併修正後再次以暫時覆寫部署，Jetson 目前執行該測試版（重開機即回原版），尚未永久安裝。

## 做法

以官方 RustDesk 1.2.0（commit b213fd09）為基底，在 scrap::codec::Encoder::new 加入 aarch64 Linux 專用的 scrap/jetson-vp8 後端：GStreamer appsrc → nvvidconv → nvv4l2vp8enc → appsink，輸出既有的 VP8 訊息，Windows 原版客戶端不需修改。初始化或編碼失敗時回退 libvpx，RUSTDESK_JETSON_VP8=0 可強制停用。補丁為 patches/jetson-vp8.patch。

未採用官方新版的原因：1.5.3 ARM64 套件在此機載入 librustdesk.so 時缺 fcntl64（GLIBC 2.27），且其字串只見桌上型 NVENC／VAAPI 後端，見 RESEARCH.md。

## 三層證據

| 層級 | 內容 | 結果 |
|---|---|---|
| 獨立管線 | GStreamer 合成畫面 | 720p VP8 硬體 47.39 FPS 對 libvpx 18.84 FPS；H.264／H.265 於 1080p、720p、1024×768 皆持有 /dev/nvhost-msenc 且可軟體解碼 |
| RustDesk 介面 | scripts/verify_jetson.rs、bench_jetson.rs 經 Encoder::new | verify 通過：1272×720 硬體並持有 msenc，1270×720 回退 libvpx，PTS、關鍵幀、碼率重建、解碼皆符合。720p 每幀編碼 8.3 ms（硬體）對 19.8 ms（libvpx） |
| 真實 Windows 連線 | Windows 原版客戶端連至 release 自訂版服務 | 連線期間 --server（/run/rustdesk-test/rustdesk）連續 212 筆取樣持有 3 個 /dev/nvhost-msenc FD，連線前 211 筆為 0；journal 出現 NVMEDIA: NVENC；客戶端顯示 VP8 並持續更新 |

H.264／H.265 於 2026-12-04 整合進 RustDesk（patches/jetson-h26x.patch）：介面測試通過，Windows 原版客戶端可在選單選取並正常顯示，連線期間持有硬體編碼器；1080p 同場單輪對照下 FPS 與 CPU 和硬體 VP8 相當（BENCHMARK.md「H.264／H.265 真實連線與 1080p 同場對照」）。「自動」仍選 VP8。

## 驗收目標對照

| 目標 | 實測 | 判定 |
|---|---|---|
| 720p 動態平均 ≥ 20 FPS | 自訂版 23.9（兩輪 24.9、22.9）；原版 25.6 | 達成，但非本專案帶來的改善，原版已達成 |
| 相同負載 CPU 降 ≥ 30% | --server 程序 81.5% → 21.9%（−73.1%）；整機忙碌 60.6% → 51.2%（−15.6%） | 程序層級達成；整機層級未達成 |
| 實際使用硬體編碼 | 真實連線中 --server 持有 msenc FD | 達成 |
| 操作延遲改善 | 自訂版 1080p 端到端：點擊全程中位數 81 ms（6 筆，67–108），畫面路徑中位數 73 ms、負載下 82 ms（見 BENCHMARK.md「端到端延遲拆解」）；原版同法量得點擊全程 114 ms（12 筆，71–136）、畫面路徑 87 ms、負載下 82 ms。點擊與輕負載有改善，負載下畫面路徑相同；樣本少且每版一輪 | 部分達成 |
| Windows 原版客戶端可連線操作 | 以同一 ID 與已儲存的固定密碼連上自訂版，畫面正常更新；鍵鼠操作未做系統性測試 | 連線與畫面達成；操作測試未完成 |
| 保留 ID、固定密碼、自建 Server、Key | 自訂版沿用 root 設定並向原自建 ID Server 註冊；回復後 8 個欄位雜湊與切換前相同 | 達成 |
| 開機自啟與回復 | 覆寫只在 /run，正式單元維持 enabled；回復演練通過 | 回復達成；重開機後自動恢復未實測（未獲授權重開機） |

## 重要發現

- 此機 X server 根視窗讀回的畫面變化率約為應用程式繪製率的一半（30 Hz 動畫只擷取到約 15 次／秒，60 Hz 約 31.8 次／秒），三種來源一致，成因未查明。這是擷取層上限，兩版同受影響，也是使用者感覺卡頓的可能來源之一；硬體編碼無法改善。
- 720p 下兩版每幀工作時間都低於 33 ms，FPS 由 RustDesk 的 30 fps 節奏與上述擷取上限決定，因此硬體編碼只反映在 CPU，不反映在 FPS。
- 1080p（使用者實際解析度）加測，自訂版 FPS 平均 28.0、--server 佔單核 41.2%、整機忙碌 47.0%。原版 1080p 同法量得 FPS 20.6、--server 120.8%、整機忙碌 65.5%（BENCHMARK.md「1080p 原版對照」）。
- debug 版加背景編譯、1080p 時使用者曾回報延遲很大；該條件不具代表性，未列入結論。
- 使用者回報的「拖曳視窗延遲很嚴重」主因不是編碼或畫面回傳，而是滑鼠移動事件在 Jetson 端排隊：RustDesk 1.2.0 逐一處理每個移動、不合併，Jetson 每秒只消化約 120–150 個；原版親手連續拖 16 秒後指標落後達 18 秒。加上 patches/mouse-coalesce.patch 後，同法量得游標到 Jetson 指標的落後中位數 10 ms（BENCHMARK.md「滑鼠移動合併修正後的親手拖曳」）；兩次動作不同，各一輪。
- xscreensaver 閒置啟動會讓桌面變全黑靜止，客戶端 FPS 歸零，量測時需避免。

## 限制與未完成

- 部署為 /run 下的暫時覆寫，重開機即回到原版；永久安裝未做，需另行授權。
- 自訂版為非 Flutter 建置，--cm 透過 RUSTDESK_CM_EXE 使用官方 1.2.0 執行檔；release 版關閉 LTO、codegen-units=16，與上游 profile 不同，且未啟用官方發行檔可能有的其他 feature。
- nvv4l2vp8enc 的碼率只能在啟動前設定，QoS 變動超過 20% 時重建管線並產生關鍵幀；寬度非 8 的倍數或高度為奇數時走 libvpx。
- 每版 720p 僅兩輪、每輪 60 秒；FPS 為品質監測每 6 秒一次的讀值平均，非逐幀統計。
- 未量測：真實應用程式（Chromium 等）的反應時間、功耗、GPU／EMC 使用率、拖曳視窗與 Chromium 捲動等個別情境、重開機後服務恢復、長時間連線穩定度。
- release 版的每幀編碼耗時統計寫入 root 專屬日誌，未取得。
