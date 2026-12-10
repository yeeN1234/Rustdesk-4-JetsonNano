# 變更記錄

版本號格式：`官方版本-nano.自己的版本`（大版本.新功能.修正），例如 `1.5.3-nano.0.2.0`。
程式內建的版本號維持官方的 1.5.3。0.1.x 以官方 1.2.0 為基底（tag `v0.1.0`～`v0.1.2`），紀錄在本檔最後，當時的文件與補丁在 `jetson/archive-1.2.0/`。

## 0.2.12（RustDesk 1.5.3）— 2026-12-10

- 修正：畫面擷取只拿得到合成器一半的畫面。在 Nano（L4T R32.7.6、GNOME Shell、60 Hz）量到，OpenGL 用翻頁交換時，合成器每出兩張，X 只讓程式讀得到其中一張；60 Hz 動畫每秒最多擷取到 30 張，實際是 20～29 張（合成器那次出幾張就是它的一半），0.2.10 修的「打字慢一拍」也是同一個原因。
  - 新增 `libs/scrap/src/x11/flipping.rs`：開始擷取畫面時，經驅動的 NV-CONTROL 擴充把 `NV_CTRL_FLIPPING_ALLOWED` 設成 0（不需要 root，也不改設定檔），最後一個擷取結束時設回原值。只用原本就連結的 libxcb，沒有新增依賴。
  - 關成功時不再啟動 0.2.10／0.2.11 的補畫（`repaint.rs`），螢幕右下角的像素不再被改；驅動沒有這個屬性或設不成時，才退回補畫。
  - `RUSTDESK_X11_NO_FLIP=0` 可停用（改用補畫）。
- 實測（同一台 Nano，1080p，GNOME 工作階段，H.265 硬體編碼）：
  - 合成器每秒出的張數 → X 讀得到的不同畫面：翻頁開 55.5 → 27.7、38.2 → 19.2；翻頁關 47.3 → 46.7、49.4 → 45.9、42.8 → 42.1。
  - 60 Hz 動畫各跑 5 次的每秒張數：0.2.11 是 21～28，這一版 4 次 31.8～33.2、1 次 28.3～33.0（那次量測中有人操作畫面）。
  - 「程式畫完到 X 讀得到」不靠補畫，兩輪各 20 次都讀得到，平均 33 與 32 ms、最慢 64 ms。
  - 連線時日誌記錄翻頁已關，中斷連線後 65 ms 內設回，重新連線再關；補畫執行緒沒有啟動。
  - 實際連線（Windows 官方 1.5.3 客戶端）：畫面明顯變順；先前遠端視窗裡偶爾出現的破圖，翻頁關掉後沒有再看到（沒有做開回去重現的對照，是否同一個原因未確認）。
- 現在的上限是擷取、轉換、編碼串行執行的每張約 31 ms；X 每秒讀得到 42～49 張。
- 已知限制：只在 GNOME 工作階段、1080p 測過；Unity 工作階段、登入畫面、4K、多螢幕沒有測，本機螢幕在連線期間會不會撕裂也沒有確認。程式被強制結束時來不及設回，翻頁會維持關閉到登出或重開機。`RUSTDESK_X11_NO_FLIP=0` 退回補畫的路徑這一版沒有重測。

## 0.2.11（RustDesk 1.5.3）— 2026-12-10

- 修正：0.2.10 的補畫在畫面連續變動時（播動畫、拖視窗）每張都補一次，60 Hz 動畫測試每秒只擷取到 19～21 張，Xorg 多用約 10% CPU；不補畫時是每秒 20～29 張（每次執行不同）。
  - `libs/scrap/src/x11/repaint.rs`：連續兩輪補畫期間都有別的畫面進來，就當成連續變動，改成等 50 ms 沒有新畫面再補一次；單獨一張（打一個字）照舊立刻補。補畫放棄一次之後也照連續變動處理。
- 實測（同一台 Nano，1080p，GNOME 工作階段）：
  - 60 Hz 動畫各跑 5 次的每秒張數：每張都補畫（用測試程式重現 0.2.10 的做法）19～21，這一版 21～28（平均 24.1），關掉補畫 19～29（平均 25.1）。每種只有 5 次，每秒 1 張左右的差距分不出來。
  - 這一版 4857 張畫面補了 734 次；0.2.10 是 1764 張補 2621 次。
  - 「程式畫完到 X 讀得到」兩輪各 20 次都讀得到，平均 30 與 35 ms、最慢 61 ms；0.2.10 是平均 28 ms、最慢 43 ms。
- 已知限制：
  - GNOME「活動」總覽開著時，補畫用的像素不會被畫出來，補畫沒有作用，在總覽裡打字仍會慢一拍。0.2.10 就是這樣，這次才發現。
  - 關掉補畫時，同樣的動畫每次執行會落在每秒約 20 張或約 29 張其中一檔，原因還沒查明；這一版沒有處理。

## 0.2.10（RustDesk 1.5.3）— 2026-12-09

- 修正：打字時遠端畫面常慢一拍。在 Nano（L4T R32.7.6、GNOME Shell）量到，合成器每出兩張畫面，X 只讓程式讀得到其中一張；單獨一次重畫（例如打一個字）有一半機率落在讀不到的那張，要等下一次重畫才擷取得到，桌面閒置時會一直等下去。
  - 新增 `libs/scrap/src/x11/repaint.rs`：合成器出一張之後，改自己一個 1×1 視窗（螢幕右下角）的顏色讓它再出一張，直到那個顏色能從 X 讀回來；畫面沒有變化時不動作。只用原本就連結的 libxcb，沒有新增依賴。
  - 擷取時比對畫面略過那個像素（`libs/scrap/src/x11/capturer.rs`），補畫本身不會被當成畫面變化。
  - `RUSTDESK_X11_REPAINT_NUDGE=0` 可停用。
- 實測（同一台 Nano，1080p）：「程式畫完到 X 讀得到」原本平均 180 ms（順的時候約 10 ms，卡的時候 200～400 ms），修正後 20 次平均 28 ms、最慢 43 ms；補畫執行緒的 CPU 約 0%，閒置時送出的張數不變。實際連線打字，延遲感明顯改善。
- 已知限制：螢幕右下角那一個像素會是接近黑色。只在 GNOME 工作階段測過；Unity 工作階段、登入畫面與多螢幕沒有測。

## 0.2.9（RustDesk 1.5.3）— 2026-12-09

- 修正：安裝與升級時不再印出三行不必要的訊息，都在 `jetson/scripts/build-deb.sh` 打包時處理：
  - 拿掉 `Suggests: curl`。程式沒有呼叫 `curl`，沒裝 `curl` 的機器每次安裝都會看到「建議套件：curl」。
  - `prerm` 的 `systemctl disable` 與 `postinst` 的 `systemctl enable` 加 `--quiet`，不再印 `Removed …rustdesk.service` 與 `Created symlink …`；開機自動啟動照樣先關再開。
- 官方腳本的這兩行若與預期不同，打包會中止，不會漏改。
- `librustdesk.so` 與 0.2.8 是同一個檔案。

`Removed` 那行是被換掉的舊版自己印的，所以從 0.2.8 以前的版本升上來還會出現一次，之後的升級才沒有。在同一台 Nano（L4T R32.7.6）實測：先升到套用同樣修改的測試包（版本 0.2.8.2）只剩 `Removed` 那行，再升到 0.2.9 三行都沒有；兩次升級後服務都啟用並執行。這一版沒有重測連線與編碼。

## 0.2.8（RustDesk 1.5.3）— 2026-12-09

- 修正：Jetson 硬體編碼每個編碼流程的第一張改為最多等 2 秒，之後每張仍是 300 ms（`libs/scrap/src/common/jetson.rs`）。第一張要配置編碼緩衝，在 Nano 上閒置時 1080p 約 50 ms、4K 約 150 ms；登入當下桌面以 4K 啟動、系統忙碌時曾超過 300 ms，H.265 與 VP8 硬體編碼接連被判定失敗，整段連線改用軟體 VP8，直到 `--server` 重啟。日誌會記錄每個編碼流程第一張的耗時。
  - 實測（Jetson Nano，L4T R32.7.6）：有負載時切到 4K，第一張 176～267 ms；登入時為 4K 的一次是 140 ms；都沒有退到軟體編碼。超過 300 ms 的情況沒有再自然重現，改用下面的延遲注入驗證。
- 測試用：`jetson-fault-test` 新增 `RUSTDESK_JETSON_FAULT=<codec>:delay<ms>`，讓第一張延後出來。延後 1000 ms 時照常接受（實測 1045 ms），繼續用硬體 H.265；延後 2500 ms 時在 2000 ms 判定逾時，改用硬體 VP8。
- 已知限制：連線中途偶爾一張超過 300 ms，仍會立刻停用該硬體編碼（官方規則是第一張失敗或連續 3 次才停用），這一版沒有改。

## 0.2.7（RustDesk 1.5.3）— 2026-12-09

- 修正：登出、登入或切換使用者時，遠端連線會自己連回，不再常跳出「遠端主機已強制關閉一個現存的連線 (os error 10054)」要按重試。官方 1.5.3 就有這個問題，0.2.5 實測也會發生。
  - 服務換掉 `--server` 時先送 SIGTERM、最多等 1.5 秒，還在才照官方原本的 `kill -9`（`src/platform/linux.rs`）。原本直接 `kill -9`，連線上還有沒讀完的資料時核心會回 RST，Windows 用戶端報 10054，直連時不會自動重試。
  - `--server` 收到 SIGTERM 時，通知每條連線的對方重新連線（用戶端會自動重試的關閉原因），等對方掛斷、最多 1 秒後結束（`src/server.rs`、`src/server/connection.rs`）。
- 已知限制：X 先結束、`--server` 自己退出的情況不經過這個流程；登出時 Unity 偶爾要等到 90 秒逾時才關閉，這段時間遠端畫面停住，原因未明，0.2.5 起就有。

## 0.2.6（RustDesk 1.5.3）— 2026-12-09

- 修正：在登入畫面已有遠端連線時登入桌面，登入畫面帳號（例如 `gdm`）底下不再留下 `rustdesk --cm` 與 `rustdesk --tray`。在 Jetson Nano 上曾留下 3 個 `--cm`，各佔滿一顆核心，直到重啟服務才消失。
  - 服務換使用者時，停掉舊的 `--server` 之後，一併結束舊帳號的 `--cm` 與 `--tray`（`src/platform/linux.rs`）。原本只結束 `--server`，新帳號的 `--server` 又沒有權限關掉舊帳號的系統匣。
  - 登入畫面帳號的 `--server` 在有使用者登入後不再啟動 `--cm`（`src/server/connection.rs`）。原本每個在登入畫面等待的連線請求，都會在登入那一刻各啟動一個。
  - 連線管理視窗自行結束時改用 `_exit`，不執行各函式庫的結束處理（`src/ui_cm_interface.rs`）。空轉的原因（0.2.5 上用 gdb 取得）：背景執行緒呼叫 `exit`，執行到 NVIDIA GLX 函式庫的結束處理時不斷 `sched_yield`，而主執行緒正卡在同一個函式庫裡等登入畫面的 X 伺服器回應，程序永遠結束不了。

## 0.2.5（RustDesk 1.5.3）— 2026-12-08

- 修正：升級時不再印出兩行看似錯誤的訊息。安裝腳本沿用官方安裝包，`jetson/scripts/build-deb.sh` 打包時改其中兩行：
  - `prerm` 刪服務檔的 `rm` 改成 `rm -f`。官方腳本刪兩個位置，但只有 `/usr/lib/systemd/system/` 有檔案，另一個位置每次都印 `rm: cannot remove '/etc/systemd/system/rustdesk.service'`。
  - `preinst` 停止服務那行的輸出不顯示。升級時舊版的 `prerm` 已停止服務並刪掉服務檔，再停一次會印 `Failed to stop rustdesk.service: Unit rustdesk.service not loaded`。
- 官方腳本的這兩行若與預期不同，打包會中止，不會漏改。
- 文件：README 的安裝一節補上核對 SHA256、確認服務、升級方式與沒有自動更新的說明。
- `librustdesk.so` 與 0.2.4 是同一個檔案。

`rm` 那行是被換掉的舊版自己印的，所以從 0.2.4 升到 0.2.5 還會出現一次，之後的升級才沒有。在同一台 Nano（L4T R32.7.6）實測：0.2.4 升到套用同樣修改的測試包（版本 0.2.4.1）只剩 `rm` 那行，再升到 0.2.5 兩行都沒有；兩次升級後服務都啟用並執行，`--server` 以使用者身分啟動，設定檔未變動。這一版沒有重測連線與編碼。

## 0.2.4（RustDesk 1.5.3）— 2026-12-08

- 變更：發行的 `librustdesk.so` 不再含建置機的目錄。0.2.3 剩下的 5 個字串來自一併編譯的 OpenSSL：engines 與 modules 的預設目錄原本指向建置時 `target/` 底下的暫時安裝目錄，現在是 `/usr/local/lib/engines-3`、`/usr/local/lib/ossl-modules`（OpenSSL 自己編譯時的預設位置）；記錄的編譯指令不再帶編譯器的絕對路徑（`jetson/scripts/relsrc-cc.sh`）。
- 新增：在 x86_64 電腦上用 Docker 交叉編譯的設定（`jetson/cross/`）。容器是 Ubuntu 18.04 加 gcc 7.5 的 aarch64 工具鏈，與 Nano 同版本。16 緒的桌機從零編譯約 7 分鐘、只改主程式約 2 分鐘，Nano 上只改主程式就要 20～33 分鐘。這一版的函式庫是交叉編譯的；做法見 `jetson/BUILD-1.5.3.md`。
- 程式碼與 0.2.3 相同。

交叉編譯的函式庫需要的 GLIBC（最高 2.27）、GLIBCXX（最高 3.4.21）與相依的 31 個函式庫都和 0.2.3 在 Nano 上編的相同。在同一台 Nano（L4T R32.7.6、1920×1080）以 `apt install` 從 0.2.3 升級，系統服務啟用並執行，`--server` 以使用者身分啟動。客戶端經服務連線，60 Hz 動態負載下 H.265、H.264、VP8 都由硬體編碼（約 30、31、29 fps，每張約 14、14、16.5 ms），「自動」選 H.265。這一版沒有重測回退路徑。

## 0.2.3（RustDesk 1.5.3）— 2026-12-07

- 修正：H.264／H.265 硬體編碼器建立失敗、改用 VP8 時，視訊服務把這次替換當成協商結果改變，又重建一次同樣的 VP8 編碼器（日誌多一行 `switch due to codec changed` 與 `Error of monitor0 service: SWITCH`）。現在建立時就以 VP8 記錄（`libs/scrap/src/common/codec.rs`、`jetson.rs`、`src/server/video_service.rs`）。
- 變更：發行的 `librustdesk.so` 幾乎不再含建置機的目錄。0.2.2 有 1164 個字串帶著建置時的絕對路徑（含使用者名稱）：Rust 的 panic 位置、kcp 的 C assert 訊息，以及 x11-dl 載入函式庫時第一個搜尋的目錄。現在 Rust 路徑以 `--remap-path-prefix` 改寫，C 原始檔以相對路徑編譯（`jetson/scripts/relsrc-cc.sh`），x11-dl 的目錄指向系統的 `/usr/lib/aarch64-linux-gnu`。做法見 `jetson/BUILD-1.5.3.md`。
- 尚未處理：剩下 5 個字串來自一併編譯的 OpenSSL，記錄它的安裝目錄（engines、modules）與編譯指令，仍含建置目錄。要去掉得把建置目錄放在不含使用者名稱的位置，留待之後的版本。

在同一台 Nano（L4T R32.7.6、1920×1080）以 `apt install` 從 0.2.2 升級，系統服務啟用並執行，`--server` 以使用者身分啟動。客戶端經服務連線，H.264、H.265、VP8 都由硬體編碼（客戶端品質監測顯示對應的編碼），「自動」選 H.265。依賴與連結的函式庫與 0.2.2 相同。回退修正以 `jetson-fault-test` 版加 `RUSTDESK_JETSON_FAULT=h265:init` 經客戶端連線驗證：H.265 建立失敗後改用硬體 VP8，整段連線只建立這兩次編碼器，不再出現 `switch due to codec changed`。

## 0.2.2（RustDesk 1.5.3）— 2026-12-05

- 修正：Ubuntu 18.04 的 sudo（1.8.21）保留呼叫者的 HOME，`sudo rustdesk --option`／`--password`／`--get-id` 因此以 root 身分寫進使用者的 `~/.config/rustdesk`，留下 root 擁有的 `RustDesk2.toml`（權限 600）。使用者的 `--server` 讀不到它之後不再儲存設定，也拒絕變更永久密碼（指令印出 `Changing permanent password was rejected by daemon`）。現在在 sudo 底下以 root 執行時改用 root 自己的 HOME，跟較新版 sudo 的預設相同（`src/platform/linux.rs`、`src/core_main.rs`）。
- 用 0.2.1 跑過上述 sudo 指令的機器：升級後把 root 擁有的 `~/.config/rustdesk/RustDesk2.toml` 移開（`mv` 即可，不需 sudo；檔內的設定會一併拿掉），再重新執行設定指令。`~/.local/share/logs/RustDesk/` 底下 root 擁有的 `option`、`password`、`get-id` 是 0.2.1 留下的記錄檔目錄，0.2.2 不再寫入。

在同一台 Nano 以 `apt install` 從 0.2.1 升級（不需下載套件）。系統服務啟用並執行，root 的 `--service` 以使用者身分啟動 `--server`，HOME 是使用者的家目錄。`sudo rustdesk --option`／`--password` 不加 `-H` 也成功，設定讀回相符，使用者目錄下不再出現新的 root 擁有檔案。客戶端經自架伺服器找得到這台，連線時 `--server` 以使用者身分啟動連線管理視窗，HOME 與介面語言都是使用者的。經服務以密碼連線後，H.264、H.265、VP8 都由硬體編碼（客戶端品質監測顯示對應的編碼），「自動」選 H.265；60 Hz 動態負載下 H.265 約 29 fps、每張約 14 ms，VP8 約 29 fps、約 16 ms。

## 0.2.1（RustDesk 1.5.3）— 2026-12-05

- 修正：以系統服務執行時，連線管理視窗（`--cm`）沿用服務的 `HOME=/root`，讀不到使用者的設定（例如介面語言）。Ubuntu 18.04 的 sudo 1.8.21 要明確加 `-H`（0.1.1 在 1.2.0 線修過，這次移植過來）。
- 新增：`jetson/scripts/build-deb.sh`，以官方 arm64 安裝包換上本版 `librustdesk.so` 打包成 `.deb`。拿掉 18.04 沒有的 `gstreamer1.0-pipewire`（官方安裝包因此在 Nano 上裝不起來）與程式沒有呼叫的 `curl`，補上實際連結到的函式庫。
- 新增（測試用）：編譯開關 `jetson-fault-test` 與環境變數 `RUSTDESK_JETSON_FAULT`，讓硬體編碼在建立時或第 N 張起失敗，用來驗證回退路徑。發行版不含。

以 0.2.0 的程式在一台 Jetson Nano（L4T R32.7.1、1920×1080）以使用者身分執行，用 Windows 1.5.3 客戶端實測：硬體 VP8、H.264、H.265 都能用且可在連線中切換，「自動」選到 H.265；鍵盤逐字輸入、剪貼簿雙向、檔案傳輸雙向（sha256 相符）正常。60 Hz 動態負載下三種硬體編碼都約 29 fps、RustDesk 程序約佔單核 42%；軟體 VP9／AV1 只有 6–9 fps、約佔單核 94–96%。把客戶端 FPS 上限調到 65 仍是約 30 fps，瓶頸在伺服器端擷取、轉換與等待硬體編碼的串行流程。

回退路徑以 `jetson-fault-test` 版在編碼器層級測過六種情境（H.265、H.264、VP8 各在建立時與第 30 張起失敗），都照設計退回；尚未經客戶端連線驗證。`.deb` 在同一台 Nano 上以 `apt-get -s` 確認不需另外下載套件，解開後函式庫齊全、主程式可執行；安裝後以系統服務執行的模式尚未實機驗證。

## 0.2.0（RustDesk 1.5.3）— 2026-12-04

基底由官方 1.2.0 換成官方 1.5.3，並把下列修改移植過來：

- 新增：Tegra 硬體編碼 VP8、H.264、H.265（`libs/scrap/src/common/jetson.rs`，編譯開關 `jetson`）。硬體出錯時 H.264／H.265 退回 VP8，硬體 VP8 退回 libvpx。
- 新增：合併排隊中的滑鼠絕對移動，只送最新位置（`RUSTDESK_MOUSE_COALESCE=0` 可關閉）。
- 修正：開程式時的動畫忙碌游標在遠端消失；改由 libXcursor 從游標主題逐格讀出。

已在一台 Jetson Nano（L4T R32.7.1、1920×1080）以使用者身分直接執行、實際連線確認：H.264 與 H.265 由硬體編碼（每張約 14 ms）、滑鼠操作、忙碌游標顯示。
尚未驗證：硬體 VP8、硬體失敗時的回退、系統服務模式、固定負載下的效能。建置方式見 `jetson/BUILD-1.5.3.md`。

## 0.1.2（RustDesk 1.2.0）— 2026-12-04

- 修正：開程式時桌面換成動畫的忙碌游標（箭頭加轉圈），XFixes 只回報 1×1 全透明影像，遠端滑鼠因此消失約 1.5 秒。改由 libXcursor 從游標主題逐格讀出，在客戶端照樣轉；讀不到時保留前一個游標（patches/cursor-anim.patch）。
- 新增（2026-12-05）：`build-deb.sh` 照官方 1.2.0 CI 的做法在 Nano 上連同 Flutter 介面編出可直接安裝的 `.deb`（Release `v0.1.2`）。現在放在 `jetson/archive-1.2.0/scripts/`。

## 0.1.1（RustDesk 1.2.0）— 2026-12-04

- 修正：連線管理視窗（官方 1.2.0 介面，由服務以 sudo 用使用者身分啟動）沿用服務的 HOME=/root，讀不到使用者的設定，介面語言等設定無效。啟動時改加 `sudo -H`（patches/cm-home.patch）。
- 新增 Flutter 介面中文缺字的字型腳本，以及永久安裝、雙機編譯交付腳本；compton 建議改為 xrender 後端。

## 0.1.0（RustDesk 1.2.0）— 2026-12-04

- 首次發布：以 RustDesk 1.2.0 為基底，加入 Tegra 硬體 VP8、硬體 H.264／H.265 編碼與滑鼠移動合併。
- 只在一台 Jetson Nano（JetPack 4.6.6）上以暫時部署測過，尚未做永久安裝與重開機驗證。說明見 jetson/README.md。

以下為開發期間的逐日紀錄。

### 2026-12-04

- 新增 patches/jetson-h26x.patch（疊在 jetson-vp8.patch 之後）：libs/scrap/src/common/jetson_h26x.rs 以 nvv4l2h264enc／nvv4l2h265enc 實作 EncoderCfg::HW；codec.rs 在 Jetson 上宣告 H.264／H.265 支援並納入協商。「自動」仍選 VP8，客戶端手動選 H264／H265 才啟用。碼率在執行中直接設定，不重建管線。初始化或編碼失敗時改用 VP8 並停止提供 H.264／H.265 直到程序重啟。RUSTDESK_JETSON_H26X=0 可停用。沿用 scrap/jetson-vp8 這個 feature 名稱。
- 新增 patches/mouse-coalesce.patch：src/server/connection.rs 的輸入執行緒在處理滑鼠移動前，先把佇列中後續連續的移動事件（同一連線、同 mask、同修飾鍵）合併成最新一筆；按鍵、滾輪、鍵盤與其他訊息維持原順序。RUSTDESK_MOUSE_COALESCE=0 可停用。用來解決親手拖曳時移動事件在 Jetson 端排隊、落後累積到十餘秒的問題（BENCHMARK.md「拖曳視窗延遲」）。

### 2026-12-03

- 新增 aarch64 Linux 專用的 scrap/jetson-vp8 功能。VP8 編碼路徑使用既有 libvpx 平面配置、GStreamer appsrc/appsink 與 nvv4l2vp8enc，並以 VP8 標頭建立 RustDesk 訊息。錯誤時回退至 libvpx；碼率變更會重建硬體管線。實際行為由獨立介面測試及 Windows 連線驗收追蹤。
- 加入原生建置、私人依賴解包、正式服務設定備份、VP8 逐幀驗證及 H.264/H.265 三解析度測試。
