# Jetson 原始碼與建置狀態

實機 checkout 位於 ~/rustdesk-src，分支 jetson-vp8，基底為官方 1.2.0 的 b213fd091cbe3d5af62bd07bfd63dbf74941cbaa。

libs/scrap/src/common/vpxcodec.rs 實作 EncoderApi、接收 pts 與 stride_align 並產生既有的 VP8 訊息。先驗證 GStreamer appsrc/appsink 的原始 VP8 影格與時間戳可供此介面使用。實機 pkg-config 可找到 gstreamer-app-1.0 1.14.5；目前 SSH 環境的 PATH 找不到 cargo 或 rustc。尚無自訂執行檔可部署。
## 已驗證原生 Rust 工具鏈

在 Jetson 個人目錄 ~/rustdesk-toolchain/prefix 安裝 Rust 1.72.1 aarch64-unknown-linux-gnu。rustc、rust-std 與 cargo 三個發行檔皆以 static.rust-lang.org 對應 sha256 檔校驗成功。實測 rustc 1.72.1 (d5c2e9c34)、cargo 1.72.1 (103a7ff2e) 可以啟動。編譯時需將 prefix/bin 放到本次 shell 的 PATH。

官方 1.2.0 的 Encoder::new 在 libs/scrap/src/common/codec.rs 按 EncoderCfg 分派。VP8 與 VP9 共用 VPX 分支，實作應檢查 config.codec，並保留原 VpxEncoder 作為初始化或編碼錯誤時的回退。
## 原生函式庫

1.2.0 官方 ARM64 CI 的 vcpkg-deps-linux.yml 從 Kingtous/rustdesk_thirdparty_lib 取用 arm64-linux。實機下載版本為 0e06b393e0c2b514cd838986ca65f0e7e4180d9d，含 libvpx.a、libyuv.a、libaom.a、libopus.a。VCPKG_ROOT 指向工具鏈目錄下的 thirdparty/vcpkg。系統 pkg-config 缺少這四項。

從既有 Ubuntu Bionic 套件庫下載 libclang1-10、libclang-common-10-dev (1:10.0.0-4ubuntu1~18.04.2)，解至工具鏈目錄下的 sysroot。LIBCLANG_PATH 指向 sysroot/usr/lib/llvm-10/lib。依賴下載及原生建置均使用一般帳號。
## 在乾淨的 1.2.0 工作樹套用

於原始碼儲存庫執行下列指令；PROJECT 指向本專案的實際路徑，TOOLCHAIN 指向上述私人建置目錄。

```bash
git switch -c jetson-vp8 b213fd091cbe3d5af62bd07bfd63dbf74941cbaa
git apply --check "$PROJECT/patches/jetson-vp8.patch"
git apply "$PROJECT/patches/jetson-vp8.patch"
cp "$PROJECT/scripts/verify_jetson.rs" libs/scrap/examples/
bash "$PROJECT/scripts/build-native.sh" "$TOOLCHAIN"
```

較舊 Git 可將第一行換成 git checkout -b。已在 Jetson 以乾淨的獨立索引驗證補丁正向套用，修正舊補丁要求預先存在空白 jetson_vp8.rs 的問題。校驗通過的補丁 SHA-256 為 7c0a6537f62ddd0f64a6ba27a01bcca7909b4d0317dd1a8d83ea77608be25b6a。build-debs.txt 列出截至此次建置已解包的 39 個 Ubuntu 開發套件與版本。完整連結與執行測試仍在進行。
## 2026-12-03 建置結果與後續修改

debug 完整執行檔以 scripts/build-native.sh 編譯成功（55 分 13 秒，--jobs 2、nice 10），`--version` 回報 1.2.0，ldd 無缺檔。補丁在原內容之外加入三項：

- src/platform/linux.rs：環境變數 RUSTDESK_CM_EXE 指定 `--cm` 與 cm 偵測所用的執行檔。本建置不含 Flutter／Sciter 介面，切換服務時指向官方 /usr/lib/rustdesk/rustdesk（同為 1.2.0，共用 /tmp/RustDesk/ipc_cm）。未設定時行為與原版相同。
- jetson_vp8.rs：iframeinterval=3600，避免預設每 30 幀一個關鍵幀。
- jetson_vp8.rs：nvv4l2vp8enc 的 bitrate 只能在 NULL／READY 狀態設定，變更須重建管線；碼率變動低於 20% 時不重建。

patches/jetson-vp8.patch 已由工作樹 `git diff HEAD` 重新產生，舊 SHA-256 不再適用。

2026-12-04 另加 patches/mouse-coalesce.patch（只動 src/server/connection.rs，與 jetson-vp8.patch 互不重疊，於其後以 `git apply` 套用）。jetson-vp8.patch 未重新產生。

同日再加 patches/jetson-h26x.patch（H.264／H.265 硬體後端，動到 codec.rs、mod.rs 並新增 jetson_h26x.rs），須在 jetson-vp8.patch 之後套用；已在 Jetson 以乾淨的 HEAD 檔案驗證兩個補丁依序套用後與工作樹逐位元相同。介面測試為 scripts/verify_h26x.rs，放進 libs/scrap/examples/ 後以 `cargo build --release -p scrap --example verify_h26x --features jetson-vp8,wayland` 建置（只開 jetson-vp8 時 scrap 本身編不過，缺 wayland 模組）。

release 版使用 scripts/build-release.sh：上游 profile 為 lto=true、codegen-units=1，在 4 GB 的 Nano 上改為 LTO 關閉、codegen-units=16，其餘（panic=abort、strip）不變。與官方發行檔比較時須註明此差異，另官方為 Flutter 版並可能啟用其他 feature。

## 兩台機器：一台編譯、一台測試

編譯會吃滿 4 顆核心，和量測搶資源。有第二台同規格的 Nano 時，可以把工具鏈目錄整個複製過去當編譯機（複製後要把 pkgconfig/*.pc 等文字檔裡寫死的舊路徑換成新路徑），測試機只負責連線與量測。

scripts/remote-build.sh 在開發機上執行：`sync` 把工作區送到編譯機（只改寫內容有變的檔案，維持增量編譯），`build` 在編譯機啟動編譯並等待，`deliver <標籤>` 把執行檔送到測試機、兩端比對 SHA-256 並印出切換指令，`all <標籤>` 一次做完。主機與目錄寫在不進版控的 scripts/remote.env。實測（2026-12-04）：編譯機首次完整編譯 41 分 34 秒；所有來源檔時間戳被更新後的重編 7 分 05 秒，且兩次產出的執行檔 SHA-256 相同。編譯機與原測試機編出的執行檔大小相同、雜湊不同（路徑不同），編譯機產出的執行檔尚未實際連線測試。

## 編成可安裝的 deb（含 Flutter 介面）

上面的 build-release.sh 只編 Rust 核心，沒有介面，連線視窗要借用官方 1.2.0 套件。scripts/build-deb.sh 則照官方 1.2.0 的 linux-arm CI 流程，在 Nano 上把 Flutter 介面一起編進去，產出可以單獨安裝的 `rustdesk-jetson-nano_1.2.0+jetson<VERSION>_arm64.deb`：

```bash
bash jetson/scripts/build-deb.sh <工具鏈目錄> [工作目錄，預設 ~/rustdesk-flutter-work]
```

版本與官方 CI 相同：flutter-elinux commit 410b3ca（Flutter 框架 3.10.1、Dart 3.0.1；CI 裡的 3.10.5 只用來下載 shader_lib 那包 x64 SDK）、flutter_rust_bridge 1.75.3，最後由 build.py 打包。系統要先裝的開發套件列在腳本開頭，清單同官方 CI，另加 fakeroot；腳本發現缺少時會印出 apt 指令並停下，不會自己 sudo。

套件名稱沿用 `rustdesk`、版本 `1.2.0+jetson<VERSION>`，比官方 1.2.0 新，裝過官方版的機器會直接升級，設定（ID、密碼、伺服器、Key）不動；檔案清單與官方 1.2.0 arm64 deb 相同。用過 install-permanent.sh 的機器要先執行 uninstall-permanent.sh，否則 systemd drop-in 仍會啟動 /opt 下的舊執行檔。

2026-12-04 在 139 號 Nano 上第一次編出來時遇到的問題，腳本都已處理：

- 工具鏈只有 rustc 與 cargo，flutter_rust_bridge 要用 rustfmt 格式化產生的程式碼。腳本會下載同版本（1.72.1）的 rustfmt，以官方 sha256 檔校驗後裝進工具鏈。
- ffigen 找的是 `<LLVM_HOME>/lib/libclang.so`，工具鏈只有 libclang-10.so.1，腳本在工作目錄建連結。
- 工具鏈的 libclang 10 找不到自己的標頭檔（stdbool.h），ffigen 會產生 `typedef bool = ...`，Dart 編譯時所有 bool 都對不上。只在產生橋接程式碼那一步把 llvm-10 的 clang 標頭目錄加進 C_INCLUDE_PATH 即可；腳本編完會檢查。
- build.py 在 cargo 之後會把 generated_bridge.dart 的 Bool 換成 Uint8，但 flutter_rust_bridge 1.75.3 要的就是 Bool，換了反而編不過。官方 CI 用 `--skip-cargo` 也不會跑這一步，腳本同樣不做。
- build.py 判斷架構時寫成 amd64，腳本重新打包時改回 arm64；同時換掉 Maintainer、Homepage 與說明，補上 libpulse0 等依賴，並以 fakeroot 讓套件內檔案屬於 root。

實測時間（4 GB Nano，--jobs 4）：Rust 函式庫首次約 50 分鐘、之後只重編 rustdesk 本體約 9 分鐘；Flutter 介面加打包約 15 分鐘。產出的 deb 已在同一台 Nano 上以覆蓋官方 1.2.0 的方式安裝，服務改跑新版、設定保留；尚未在乾淨系統上全新安裝，也還沒用這個 deb 實際遠端連線。
