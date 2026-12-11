# 在 Jetson Nano 上建置（基底 RustDesk 1.5.3）

適用：Jetson Nano、L4T R32.7.x（Ubuntu 18.04、GLIBC 2.27）。官方 1.5.3 的 arm64 安裝包在這個系統上無法載入
`librustdesk.so`（`undefined symbol: fcntl64`），所以只重編這個函式庫，介面沿用官方安裝包裡的 Flutter 檔案。

只是要安裝的話不必自己編，直接用 Releases 頁面的 `.deb`。

## 需要的東西

- Rust 1.75
- vcpkg 的 libvpx、libyuv、libaom、opus（arm64-linux）
- 系統的 GStreamer 1.14 開發套件與 L4T 的 `nvv4l2*enc` 元件
- `src/bridge_generated.rs`、`src/bridge_generated.io.rs`：以 flutter_rust_bridge_codegen 1.80.1 從 `src/flutter_ffi.rs` 產生
- 官方 `rustdesk-1.5.3-aarch64.deb`（取其中的 Flutter 介面檔案與安裝腳本）

## 編譯

```bash
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build --release --locked --jobs 2 --lib --features flutter,unix-file-copy-paste,jetson
```

產物是 `target/release/liblibrustdesk.so`，用它取代官方安裝包解開後 `usr/share/rustdesk/lib/librustdesk.so`。

4 GB 記憶體的 Nano 請用 `--jobs 2`，編譯時關掉瀏覽器等其他程式：`--jobs 4` 加上桌面程式曾把記憶體與 2 GB
置換空間用滿，機器失去回應。`--jobs 2` 一次完整的主程式重編約 20 分鐘。LTO 關閉、`codegen-units=16`
與上游的 release 設定不同，也是為了記憶體。

## 不把建置機的路徑編進函式庫

Rust 的 panic 位置、C 的 assert 訊息與 x11-dl 的函式庫目錄，都會把建置時的絕對路徑（含使用者名稱）編進
`librustdesk.so`。0.2.3 起發行版在原始碼根目錄這樣設定後再編譯：

```bash
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/rustdesk"
install -D -m 755 jetson/scripts/relsrc-cc.sh ../tools/cc && ln -sf cc ../tools/c++
export PATH="$(cd ../tools && pwd):$PATH" CC=cc CXX=c++
```

- `--remap-path-prefix`：Rust 原始碼路徑改成 `/cargo/...`、`/rustdesk/...`，`$HOME` 那條收其餘路徑；同一路徑符合多條時以後面的為準。
- `relsrc-cc.sh`：Ubuntu 18.04 的 gcc 7 沒有 `-fmacro-prefix-map`，改讓位於目前目錄底下的 C/C++ 原始檔以相對路徑傳給編譯器（例如 kcp 的 `ikcp.c`）。
- 一併編譯的 OpenSSL 會記錄兩樣東西。一是 engines 與 modules 的目錄（`ENGINESDIR`、`MODULESDIR`），預設是它在 `target/` 底下的暫時安裝目錄；
  `relsrc-cc.sh` 把這兩個定義改成 `/usr/local/lib/engines-3`、`/usr/local/lib/ossl-modules`，也就是 OpenSSL 自己編譯時的預設位置。
  二是編譯指令，所以 `CC` 要寫成 `cc`、由 `PATH` 找到包裝腳本，不能寫絕對路徑。
- X11 開發套件若不是裝在系統目錄（例如另外解開的 sysroot），x11-dl 會把那個目錄編進去當成載入函式庫時第一個搜尋的位置。
  把相關的 `.pc`（xcursor、xft、xinerama、xtst）複製一份、`libdir` 改成 `/usr/lib/aarch64-linux-gnu`，放在 `PKG_CONFIG_PATH`
  最前面；連結時仍經 `LIBRARY_PATH` 找到開發檔。

改了 `RUSTFLAGS` 或 `CC` 會整個重編。編完用 `strings target/release/liblibrustdesk.so | grep "$HOME"` 檢查。
應該沒有任何輸出。

## 在 x86_64 電腦上交叉編譯

Nano 只有 4 GB 記憶體，主程式只能用一兩個工作編，一次 20～33 分鐘。`jetson/cross/` 是在 x86_64 Linux 電腦上用 Docker
編出同樣函式庫的設定，0.2.4 起的發行版用它編譯。電腦上只需要 Docker，其餘都在容器裡。

```bash
mkdir -p ~/rustdesk-cross/{image,tools,cargo,thirdparty} && cd ~/rustdesk-cross
cp <原始碼>/jetson/cross/{Dockerfile,arm64-dev.txt} image/ && cp <原始碼>/jetson/cross/build.sh .
docker build -t rustdesk-cross:bionic image/
install -m 755 <原始碼>/jetson/scripts/relsrc-cc.sh tools/cc
ln -sf cc tools/aarch64-linux-gnu-gcc && ln -sf cc tools/aarch64-linux-gnu-g++
# src/ 放原始碼；thirdparty/vcpkg/installed/arm64-linux 放在 Nano 上編好的 libvpx、libyuv、opus、aom
./build.sh            # 產物：src/target/aarch64-unknown-linux-gnu/release/liblibrustdesk.so
```

- 容器是 Ubuntu 18.04（x86_64）加 `crossbuild-essential-arm64`（gcc 7.5）與 arm64 的開發套件，版本與 Nano 的系統相同，
  編出來的函式庫需要的 GLIBC、GLIBCXX 與相依函式庫和在 Nano 上編的一樣。
- 建映像時 `libglib2.0-0`、`libgdk-pixbuf2.0-0`、`libgtk-3-0` 的安裝後腳本會印 `Exec format error`：它們要執行 arm64 的程式來產生快取檔。
  編譯只用到標頭與函式庫檔，不受影響。
- 原始碼掛在 `/rustdesk`、cargo 目錄掛在 `/cargo`，路徑本來就不含建置機的目錄，不必設 `RUSTFLAGS`；`tools/` 放在 `PATH` 最前面，
  `relsrc-cc.sh` 依呼叫時的名稱轉給 `/usr/bin/aarch64-linux-gnu-gcc`。
- pkg-config 的目錄要用目標專屬的 `PKG_CONFIG_LIBDIR_aarch64_unknown_linux_gnu`。設成不分目標的 `PKG_CONFIG_LIBDIR`，
  編譯過程中在 x86_64 上執行的建置程式會找不到主機的 OpenSSL。
- `build.sh [features] [jobs]`：預設 `flutter,unix-file-copy-paste,jetson`、10 個工作，以較低優先權執行。
- 打包（`build-deb.sh`）與實測仍在 Nano 上做。

## 打包 .deb

```bash
bash jetson/scripts/build-deb.sh rustdesk-1.5.3-aarch64.deb target/release/liblibrustdesk.so 1.5.3-nano.0.2.14 out/
```

腳本只換掉官方安裝包裡的 `librustdesk.so`、改寫 control（版本、說明、依賴），systemd 服務沿用官方；
安裝腳本也沿用官方，只改四行，把升級時多餘的訊息收掉（`prerm` 的 `rm` 改 `rm -f`、`preinst` 停止服務的輸出不顯示、`prerm` 的 `systemctl disable` 與 `postinst` 的 `systemctl enable` 加 `--quiet`）。
依賴拿掉了 18.04 沒有的 `gstreamer1.0-pipewire`（只有 Wayland 擷取用得到）與程式沒有呼叫的 `curl`，
加上函式庫實際連結到的 GStreamer、PulseAudio、libXtst、libXcursor，在一般 L4T 映像上不必連網就能安裝。

## 執行期開關

- `RUSTDESK_JETSON_VP8=0`：VP8 改用 libvpx
- `RUSTDESK_JETSON_H26X=0`：不提供 H.264／H.265
- `RUSTDESK_MOUSE_COALESCE=0`：不合併滑鼠移動
- `RUSTDESK_X11_NO_FLIP=0`：擷取畫面期間不關 OpenGL 翻頁（X 只讀得到合成器一半的畫面，改用下面的補畫）
- `RUSTDESK_X11_REPAINT_NUDGE=0`：不做補畫（只在翻頁關不掉、或設了 `RUSTDESK_X11_NO_FLIP=0` 時才會用到；合成器出一張後再讓它出一張，讓 X 讀得到最新畫面）
- `RUSTDESK_X11_CAPTURE_AHEAD=0`：不另開執行緒讀畫面（讀畫面、轉換、編碼依序執行，畫面沒變也照幀率讀）

以系統服務執行時，這些變數要加在服務的環境（例如 `systemctl edit rustdesk` 加 `Environment=...`）。

## 測試回退路徑

編譯時把 `jetson` 換成 `jetson-fault-test`，就能用環境變數讓硬體編碼故意失敗：

```bash
cargo build --release --locked --jobs 2 --lib --features flutter,unix-file-copy-paste,jetson-fault-test
RUSTDESK_JETSON_FAULT=h265:init  ...   # 建立 H.265 編碼器時失敗
RUSTDESK_JETSON_FAULT=h265:300   ...   # 第 300 張起編碼失敗
RUSTDESK_JETSON_FAULT=vp8:init   ...   # 也可用 vp8、h264
RUSTDESK_JETSON_FAULT=h265:delay1000 ...  # 每個編碼流程的第一張晚 1000 ms 才出來
```

這個開關只供測試，發行版不包含。

2026-12-05 以 1.5.3-nano.0.2.1 在 Nano（1920×1080）上測過六種情境：H.265、H.264、VP8 各在建立時失敗、以及第 30 張起失敗。
結果都照設計：H.264／H.265 退到硬體 VP8，並且不再提供 H.264／H.265；硬體 VP8 建立時失敗改用 libvpx，編碼中失敗則之後的
編碼器都改用 libvpx。測試程式直接呼叫 `scrap::codec::Encoder`（編碼器層級），沒有經過客戶端連線。

2026-12-07 以 1.5.3-nano.0.2.3 的 `jetson-fault-test` 版加 `RUSTDESK_JETSON_FAULT=h265:init`，以使用者身分執行 `--server`，
用 Windows 1.5.3 客戶端（偏好 H.265）實際連線：日誌出現 `Jetson H.264/H.265 initialization failed, using VP8`，之後改由硬體 VP8 編碼，
整段連線只建立這兩次編碼器，沒有 `switch due to codec changed`（0.2.2 會多重建一次）。
