# jetson/

Jetson Nano 版的建置說明、腳本與舊版資料。安裝與使用請看根目錄的 [README.zh-TW.md](../README.zh-TW.md)（繁體中文）或 [README.md](../README.md)（English）。

Build notes, scripts and archived material for the Jetson Nano build. Start from the top-level [README.md](../README.md).

- `BUILD-1.5.3.md`：在 Nano 上編譯 `librustdesk.so`、打包 `.deb`、測試回退路徑 / build, packaging and fallback testing
- `scripts/build-deb.sh`：由官方 arm64 安裝包做出 Jetson 版 `.deb` / makes the Jetson `.deb` from the official arm64 package
- `scripts/measure.sh`、`desktop-workload.py`、`sample-server.py`：60 Hz 負載下的 CPU 與 FPS 量測 / CPU and FPS measurement under a 60 Hz workload
- `scripts/make-cjk-font.py`、`install-cjk-font.sh`：介面中文缺字的字型 / CJK font workaround for the UI
- `archive-1.2.0/`：舊版（官方 1.2.0 為基底、0.1.x）的文件、補丁、腳本與量測記錄 / the old 1.2.0-based line (0.1.x)
