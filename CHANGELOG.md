# 修改紀錄（Jetson Nano 分支）

版本號為本分支自己的編號（大版本.新功能.修正），與上游 RustDesk 的 1.2.0 無關。

## 0.1.2（2026-12-04）

- 修正：開程式時桌面換成動畫的忙碌游標（箭頭加轉圈），XFixes 只回報 1×1 全透明影像，遠端滑鼠因此消失約 1.5 秒。改由 libXcursor 從游標主題逐格讀出，在客戶端照樣轉；讀不到時保留前一個游標（patches/cursor-anim.patch）。

## 0.1.1（2026-12-04）

- 修正：連線管理視窗（官方 1.2.0 介面，由服務以 sudo 用使用者身分啟動）沿用服務的 HOME=/root，讀不到使用者的設定，介面語言等設定無效。啟動時改加 `sudo -H`（patches/cm-home.patch）。
- 新增 Flutter 介面中文缺字的字型腳本，以及永久安裝、雙機編譯交付腳本；compton 建議改為 xrender 後端。

## 0.1.0（2026-12-04）

- 首次發布：以 RustDesk 1.2.0 為基底，加入 Tegra 硬體 VP8、硬體 H.264／H.265 編碼與滑鼠移動合併。
- 只在一台 Jetson Nano（JetPack 4.6.6）上以暫時部署測過，尚未做永久安裝與重開機驗證。說明見 jetson/README.md。

以下為開發期間的逐日紀錄。

### 2026-12-04

- 新增 patches/jetson-h26x.patch（疊在 jetson-vp8.patch 之後）：libs/scrap/src/common/jetson_h26x.rs 以 nvv4l2h264enc／nvv4l2h265enc 實作 EncoderCfg::HW；codec.rs 在 Jetson 上宣告 H.264／H.265 支援並納入協商。「自動」仍選 VP8，客戶端手動選 H264／H265 才啟用。碼率在執行中直接設定，不重建管線。初始化或編碼失敗時改用 VP8 並停止提供 H.264／H.265 直到程序重啟。RUSTDESK_JETSON_H26X=0 可停用。沿用 scrap/jetson-vp8 這個 feature 名稱。
- 新增 patches/mouse-coalesce.patch：src/server/connection.rs 的輸入執行緒在處理滑鼠移動前，先把佇列中後續連續的移動事件（同一連線、同 mask、同修飾鍵）合併成最新一筆；按鍵、滾輪、鍵盤與其他訊息維持原順序。RUSTDESK_MOUSE_COALESCE=0 可停用。用來解決親手拖曳時移動事件在 Jetson 端排隊、落後累積到十餘秒的問題（BENCHMARK.md「拖曳視窗延遲」）。

### 2026-12-03

- 新增 aarch64 Linux 專用的 scrap/jetson-vp8 功能。VP8 編碼路徑使用既有 libvpx 平面配置、GStreamer appsrc/appsink 與 nvv4l2vp8enc，並以 VP8 標頭建立 RustDesk 訊息。錯誤時回退至 libvpx；碼率變更會重建硬體管線。實際行為由獨立介面測試及 Windows 連線驗收追蹤。
- 加入原生建置、私人依賴解包、正式服務設定備份、VP8 逐幀驗證及 H.264/H.265 三解析度測試。
