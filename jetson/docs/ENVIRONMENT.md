# 測試環境

Jetson Nano Developer Kit，Tegra210，4 GB，Ubuntu 18.04／L4T R32.7.6／JetPack 4.6.6（設備規格由使用者提供）。SSH 實測為 aarch64、GLIBC 2.27，GStreamer 1.14.5。X11 HDMI-0 使用 1920×1080、60 Hz。

RustDesk 1.2.0 的 systemd 服務執行於 root，實機觀察到 root 的 --service、--server 及 user 的 --cm。Windows 已安裝 RustDesk 1.5.3+71。使用者回報既有連線使用 VP8，自建伺服器及固定密碼已設妥。此處未保存認證資料。
