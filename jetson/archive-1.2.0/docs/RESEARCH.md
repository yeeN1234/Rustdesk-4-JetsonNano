# 官方 ARM64 套件實機查核

2026-12-03 在 Jetson 查詢 GitHub Releases API，最新穩定版為 [1.5.3](https://github.com/rustdesk/rustdesk/releases/tag/1.5.3)。官方 deb 的 SHA-256 比對 GitHub digest 成功：

    fa85e8d3ccd45e2e303c2d1359af5dc51aa93d880e39ba47c9b04bfabd82ae19

主機 glibc 2.27。readelf 所見最高 GLIBC 版本為 launcher 2.17、librustdesk.so 2.27、Flutter GTK 2.18。對 librustdesk.so 執行 ldd 未報缺少函式庫。apt-get -s install 卻因 gstreamer1.0-pipewire 無可安裝候選而失敗。正式服務保持 active。可繼續查核解包版本的 X11 路徑與實際編碼後端；套件模擬結果無法直接判定這兩項。
## 解包版實際載入結果

在獨立 HOME、XDG 設定目錄中執行 1.5.3 的 `rustdesk --version`，載入 librustdesk.so 時報 `undefined symbol: fcntl64`，沒有輸出版本。啟動器仍回傳 0。因此在此機上，僅查 GLIBC 版本標記與 ldd 的缺檔輸出不足以判定相容。X11 擷取尚未開始。

對發行檔 librustdesk.so 查找字串，發現 h264_nvenc 與 h264_vaapi，未發現 h264_nvmpi、h264_v4l2m2m 或 nvv4l2vp8enc。這僅是後端名稱線索。現階段選擇與已安裝版本一致的 1.2.0 作為 VP8 整合基底。
