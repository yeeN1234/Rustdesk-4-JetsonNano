# archive-1.2.0/

舊版（以官方 RustDesk 1.2.0 為基底，版本 0.1.0–0.1.2，tag `v0.1.0`～`v0.1.2`）的資料，原樣保留供查閱。
這一版的程式碼已由 1.5.3 為基底的版本取代；文件裡的路徑（`libs/scrap/src/common/jetson_vp8.rs`、
`jetson/scripts/...` 等）指的是當時的位置，要對照程式請切到上述 tag。

Material of the old line based on official RustDesk 1.2.0 (versions 0.1.0–0.1.2, tags `v0.1.0`–`v0.1.2`), kept as is
for reference. Its code has been replaced by the 1.5.3-based version; paths inside these documents refer to that
release, so check out one of those tags to follow them. `scripts/build-deb.sh` builds the 1.2.0-line `.deb` with the Flutter UI;
run it from a checkout of commit `34cbf880` on branch `jetson-nano`, the last commit of that line. A built `.deb` is attached to release `v0.1.2`.

- `docs/`：量測（BENCHMARK）、建置、回復、研究與驗收報告
- `logs/`：量測原始記錄
- `patches/`：可套在乾淨官方 1.2.0 上的補丁
- `scripts/`：當時的建置、暫時部署／回復、永久安裝與延遲探針腳本。其中 `build-deb.sh` 編出含 Flutter 介面的 1.2.0 線 `.deb`，要在分支 `jetson-nano` 的 commit `34cbf880`（1.2.0 線最後一個 commit）的工作樹根目錄執行；編好的 `.deb` 附在 Release `v0.1.2`
- `build-debs.txt`：當時建置用的 Ubuntu 開發套件清單
