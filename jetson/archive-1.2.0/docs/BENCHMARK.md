# Jetson Nano 實測

2026-12-03，user 帳號，正式 RustDesk 服務持續運作。以 scripts/compare-vp8.sh 依序執行一次。輸入為 I420 的移動球，1280×720、300 幀、30 fps 時間戳，目標 2 Mbps、關鍵幀間隔 60。sink 不等待時鐘。耗時包括啟動、產生影格、編碼及結束；硬體路徑含 nvvidconv。

| VP8 路徑 | 經過秒數 | 使用者 CPU 秒 | 核心 CPU 秒 | 吞吐量 fps |
|---|---:|---:|---:|---:|
| libvpx，4 threads，realtime | 15.922 | 18.228 | 4.472 | 18.84 |
| Tegra V4L2，NVMM | 6.331 | 5.520 | 0.668 | 47.39 |

硬體路徑回報 NVMEDIA: NVENC。每 300 幀的程序 CPU 時間由 22.700 秒降至 6.188 秒（72.7%）。這組資料僅涵蓋 GStreamer 合成畫面。RustDesk 連線、實際碼率、畫質與端到端延遲待測。
## 逐幀 VP8 封包與軟體解碼

scripts/probe-vp8.py 在 Jetson 實測通過。1280×720 I420，以一幀送入、等待一幀回傳的方式連續執行 32 次；32 個壓縮封包的 PTS 全部與輸入相同。vp8dec 逐幀解碼成功，輸出尺寸與抽樣亮度檢查通過。驅動記錄顯示 NVMEDIA: NVENC。

設定 iframeinterval=10 後，從 VP8 標頭辨識到的關鍵幀只有索引 0，且該幀的 DELTA_UNIT 旗標與實際內容矛盾。整合須從有效 VP8 標頭判斷 key，並另外驗證請求關鍵幀或重建編碼器時的恢復行為。這次測試使用緊密排列的 I420；有 padding 的擷取影格仍待驗證。
## H.264 與 H.265 硬體編碼

2026-12-03，scripts/verify-h26x.py。各組 120 幀 I420 移動球，30 fps 時間戳、2 Mbps 目標、GOP 30。六組均在輸出首幀時確認本程序持有 /dev/nvhost-msenc；每組均用 FFmpeg 軟體解碼器解出 120 幀並核對解析度。解析器回報關鍵幀索引均為 0、30、60、90。

| 編碼 | 解析度 | 管線 FPS | 程序 CPU 秒 | 實際 kbps |
|---|---|---:|---:|---:|
| H.264 | 1280×720 | 43.24 | 2.680 | 143.2 |
| H.265 | 1280×720 | 43.51 | 2.662 | 364.8 |
| H.264 | 1920×1080 | 20.52 | 5.529 | 185.3 |
| H.265 | 1920×1080 | 20.46 | 5.606 | 672.2 |
| H.264 | 1024×768 | 51.77 | 2.211 | 132.7 |
| H.265 | 1024×768 | 53.82 | 2.203 | 326.7 |

每組單次測量。計時涵蓋合成畫面、格式轉換、編碼、解析與寫入暫存檔；解碼在計時後執行。背景有 Cargo 編譯，這批數據供功能驗證與初步吞吐量參考。RustDesk H.264/H.265 協商、客戶端呈現與操作延遲待驗收。
## 原版 Windows 連線的靜態讀值

2026-12-03，Windows RustDesk 1.5.3+71 連至 Jetson 原版 1.2.0。使用者確認可見桌面，截圖中顯示 Chromium 新分頁。品質監測顯示 VP8、4:2:0、FPS 0、Delay 0 ms、Speed 0.01 kB/s、Target Bitrate 5184 kb。此為單張靜態讀值；動態平均 FPS、輸入至畫面呈現延遲及硬體啟用仍需各自驗證。自動 F8 測試未在 Jetson 測試視窗收到對應事件。
## RustDesk 介面層驗證（scrap::codec::Encoder）

2026-12-03，debug 組態，scripts/verify_jetson.rs 經 `cargo run -p scrap --example verify_jetson --features wayland,jetson-vp8` 編譯並執行，結束碼 0。輸出：

    width=1272 frames=12 msenc_fd=true decode=ok
    width=1270 frames=12 msenc_fd=false decode=ok

1272×720（Y stride 有 padding）走 Encoder::new 取得硬體後端，12 幀逐幀回傳 VP8 訊息，PTS 相符、關鍵幀旗標與 VP8 標頭一致、碼率 2000→1500 kbps 重建後首幀為關鍵幀、libvpx 逐幀解碼成功，且本程序持有 /dev/nvhost-msenc。1270×720 觸發幾何檢查並回退 libvpx，未持有編碼裝置。這層證據只涵蓋 scrap 介面，不代表 RustDesk 連線。
## RustDesk 介面層逐幀耗時（scripts/bench_jetson.rs）

2026-12-03，debug 組態的 scrap，1280×720、150 幀移動圖樣、2300 kbps，無背景編譯。經 Encoder::new 與 bgra_to_i420，量每幀轉換與 encode_to_message 的牆鐘時間。RUSTDESK_JETSON_VP8=0 為同一程式走 libvpx。

| 路徑 | 轉換 ms | 編碼平均 ms | 編碼最大 ms | 平均封包位元組 |
|---|---:|---:|---:|---:|
| Jetson 硬體（不限速） | 2.15 | 8.32 | 17.79 | 8633 |
| libvpx（不限速） | 2.19 | 19.82 | 29.55 | 13772 |
| Jetson 硬體（30 fps 節奏） | 2.18 | 8.28 | 12.57 | 8633 |

硬體路徑每幀編碼時間約為 libvpx 的 42%。熱點在 C 函式庫與硬體，debug／release 差異對此表影響有限，仍屬介面層證據。

## X11 擷取成本與畫面實際變化率（scripts/capture_rate.rs）

同日，1280×720，以 RustDesk 的 X11 擷取器（xcb_shm_get_image 加整幀比對）輪詢。單次擷取約 5.8–7.2 ms，含 I420 轉換約 6.1 ms（debug 組態）。

| 桌面內容 | 來源繪製率 | 擷取到的畫面變化率 |
|---|---:|---:|
| 靜止桌面 | — | 0.4 /s |
| Tk 動畫 30 Hz（文字版／輕量版） | 約 29 /s | 15.5／15.1 /s |
| GStreamer ball 30 fps → ximagesink | 30 /s | 15.3 /s |
| Tk 動畫 60 Hz（輕量版／文字版） | 約 58 /s | 31.8／31.8 /s |

此機 X server 的根視窗讀回內容，變化率約為應用程式繪製率的一半，三種來源一致。這是擷取層的上限，原版與自訂版同受影響：30 fps 的本機動畫經 RustDesk 最多只會呈現約 15 FPS。成因未查明（Tegra X 驅動行為，未改動驅動）。因此正式對照改用 60 Hz 動畫（desktop-workload.py --hz 60），可擷取變化率約 31.8 /s，足以檢驗 20 FPS 目標。先前「30 Hz、90 次更新」的預演數字只代表 Tk 提交次數。

## debug 自訂版 720p 連線預跑（僅驗證量測流程）

同日，30 Hz 舊負載、60 秒，Windows 1.5.3+71 連線中。品質監測 7 次讀值為 15–16 FPS、VP8；--server 平均佔單核 23.0%（最大 26.0%），整機忙碌 40.0%，RSS 90 MiB，主機 RAM 987 MiB；期間 --server 持續持有 3 個 /dev/nvhost-msenc FD。FPS 受上述 15 /s 擷取上限限制，此筆不作為效能結論。

debug 自訂版改用 60 Hz 負載（60 秒，drawn=3512、skipped=88）：--server 平均佔單核 31.7%（最大 39.0%），整機忙碌 51.7%，RSS 94 MiB，主機 RAM 992 MiB。該輪 Windows 端進入鎖定畫面，未取得 FPS 讀值。
## 真實 Windows 連線對照：720p、60 Hz 動畫（正式量測）

2026-12-03。Jetson 桌面 1280×720@60，scripts/measure.sh：desktop-workload.py --hz 60 跑 60 秒，啟動 3 秒後以 sample-server.py 取 52 個 1 秒樣本。Windows RustDesk 1.5.3+71 以同一 ID 連線，畫質設定未更動（Target Bitrate 2304 kb、VP8、4:2:0）。FPS 為客戶端品質監測在負載期間每 6 秒擷取一次、共 7 次讀值的平均。無背景編譯。

### 原版 1.2.0（/usr/lib/rustdesk/rustdesk --server）

| 輪次 | FPS 平均（範圍） | --server 佔單核 % 平均／最大 | 整機忙碌 % | --server RSS | 主機 RAM | Delay |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 25.4（23–28） | 82.3／93.9 | 60.9 | 77 MiB | 1008 MiB | 0–2 ms |
| 2 | 25.7（22–32） | 80.6／98.9 | 60.3 | 77 MiB | 1008 MiB | 0–1 ms |

整機忙碌包含動畫程式、Xorg 與 --cm。

### 自訂 release 版（/run/rustdesk-test/rustdesk --server，scrap/jetson-vp8）

| 輪次 | FPS 平均（範圍） | --server 佔單核 % 平均／最大 | 整機忙碌 % | --server RSS | 主機 RAM | Delay |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 24.9（24–26） | 22.2／26.0 | 51.3 | 71 MiB | 1002 MiB | 0–2 ms |
| 2b | 22.9（21–27） | 21.6／26.0 | 51.0 | 73 MiB | 1005 MiB | 0–2 ms |

第 2 輪原始嘗試作廢：開始約 22 秒後 Jetson 的 xscreensaver 因閒置啟動，桌面變為全黑靜止，客戶端 FPS 歸零（原始資料保留於 logs/measure-custom-release-run2-*.jsonl）。以 xscreensaver-command -deactivate 喚醒，並在量測期間每 5 秒送一次後重跑為 2b；此舉每 5 秒多執行一個短命程序，原版兩輪未使用。

### 720p 對照結論

| 指標 | 原版（兩輪平均） | 自訂 release（兩輪平均） | 變化 |
|---|---:|---:|---:|
| Windows 端 FPS | 25.6 | 23.9 | −6.6% |
| --server CPU（單核 %） | 81.5 | 21.9 | −73.1% |
| 整機忙碌 % | 60.6 | 51.2 | −15.6% |
| --server RSS | 77 MiB | 72 MiB | −5 MiB |
| 主機 RAM | 1008 MiB | 1004 MiB | 持平 |

- 20 FPS 目標：兩版皆達成（原版本來就達成）。自訂版 FPS 未提升，兩輪平均略低 1.7 FPS，每版僅兩輪、讀值範圍重疊，差異未達可判定程度。兩版的每幀工作時間都低於 30 fps 節奏的 33 ms，FPS 上限由 RustDesk 的 30 fps 節奏與此機約 31.8 次／秒的可擷取畫面變化率決定，硬體編碼無法再拉高。
- CPU 降 30% 目標：--server 程序 CPU 降 73.1%，達成。整機忙碌只降 15.6%，未達 30%；整機數字中動畫程式、Xorg 與 --cm 佔大宗，兩版相同。
- 組態差異：原版為官方 Flutter 發行檔；自訂版為非 Flutter 建置、LTO 關閉、codegen-units=16。

### 硬體編碼證據（release 版真實連線）

logs/release-connection-evidence.log：20:27 切換後至 20:41，root 記錄程序每 2 秒取樣。連線前 211 筆 msenc_fds=0，連線期間 212 筆 msenc_fds=3，--server 執行檔為 /run/rustdesk-test/rustdesk；journal 在連線建立時出現 NVMEDIA: NVENC。Windows 品質監測顯示 VP8、畫面持續更新。release 組態的 log::info 寫入 root 專屬日誌檔，一般帳號讀不到，故每 5 秒的編碼耗時統計未取得。

### 1080p 加測（使用者實際解析度）

自訂 release 版，桌面 1920×1080@60，同負載一輪：FPS 平均 28.0（26–29），--server 佔單核 41.2%（最大 44.0%），整機忙碌 47.0%，RSS 88 MiB，主機 RAM 1101 MiB，Target Bitrate 5184 kb，msenc_fds=3。

## 端到端延遲拆解（scripts/latency-*.py）

2026-12-03，自訂 release 版（硬體 VP8）、Jetson 桌面 1920×1080@60、Windows RustDesk 1.5.3+71 區網連線，畫質設定未更動。原版未量（尚未回復）。

方法：Jetson 桌面顯示 60 Hz 的 10 位元 Gray code 幀計數與一塊點擊板（latency-target.py），每次繪製後以一次 X 往返確認再記時間。Windows 端探針（latency-probe.py）以 GDI 擷取 RustDesk 視窗內那一小塊，記錄每個新幀號首次出現的時間、點擊板翻色時間與左鍵按下時間；兩機時鐘偏移在量測前後各以 ssh 往返量一次（RTT 2–4 ms，前後偏移差 ≤ 1.2 ms）。探針取樣週期 13–16 ms，所以每筆讀值含 0–16 ms 的取樣誤差，另含 Windows 顯示合成時間。

| 項目 | 樣本 | 中位數 | p10 | p90 | 最大 |
|---|---:|---:|---:|---:|---:|
| 畫面路徑（Jetson 畫完 → Windows 看得到），輕負載 60 秒 | 1722 | 73 ms | 57 | 88 | 113 |
| 畫面路徑，加 desktop-workload.py 60 Hz 負載 30 秒 | 853 | 82 ms | 68 | 92 | 114 |
| 點擊：Windows 按下 → Jetson 應用程式收到事件 | 6 | 8 ms | 4 | 21 | 21 |
| 點擊：應用程式收到 → 畫完 | 6 | 1 ms | 1 | 1 | 1 |
| 點擊：畫完 → Windows 看得到 | 6 | 70 ms | 63 | 85 | 85 |
| 點擊全程（Windows 按下 → Windows 看到變化） | 6 | 81 ms | 67 | 108 | 108 |
| Jetson 本機 XTest 注入 → 應用程式收到事件 | 20 | 1.9 ms | — | — | 6.6 |

Windows 端顯示的畫面更新率為 28.4–28.7 次／秒。點擊共送出 12 次、Jetson 收到 12 次，Windows 端輪詢只抓到其中 6 次按下時間，故點擊拆解為 6 筆。

結論：在這個條件下，RustDesk 這條路的全程延遲約 70–110 ms，其中輸入方向約 10 ms，其餘幾乎都在「擷取 → 編碼 → 傳輸 → 解碼 → 顯示」的回程。測試用的 Tk 程式本身反應約 1 ms，因此這組數字不含真實應用程式（Chromium 等）在 Nano 上的反應時間，也不含記憶體吃緊或用到 swap 時的情況。負載期間 top 單次取樣顯示 Xorg 45%、compton 45%、rustdesk 40%（佔單核）；compton 是桌面合成器，是否與「X 讀回變化率只有繪製率一半」有關尚未驗證。

原始資料：logs/latency-video-1080p-release.json、logs/latency-click-1080p-release.json、logs/latency-video-1080p-release-loaded.json、logs/latency-target-run1.log 至 run3.log。

## 1080p 原版對照（回復後，2026-12-03 23:03 起）

回復到原版 1.2.0（/usr/lib/rustdesk/rustdesk --server，未持有 /dev/nvhost-msenc）後，以與自訂版 1080p 加測相同的方法各量一輪：桌面 1920×1080@60、measure.sh 60 Hz 負載 60 秒、52 個 1 秒樣本；FPS 為品質監測每 6 秒一次、共 7 次讀值。畫質設定未更動（Target Bitrate 5184 kb、VP8、4:2:0）。

| 指標 | 原版 1.2.0（libvpx） | 自訂 release（硬體 VP8） | 變化 |
|---|---:|---:|---:|
| Windows 端 FPS 平均（範圍） | 20.6（20–21） | 28.0（26–29） | +36% |
| --server 佔單核 % 平均／最大 | 120.8／125.9 | 41.2／44.0 | −65.9% |
| 整機忙碌 % | 65.5 | 47.0 | −28.2% |
| --server RSS | 125 MiB | 88 MiB | −37 MiB |
| 主機 RAM 使用 | 1163 MiB | 1101 MiB | −62 MiB |

每版僅一輪，兩輪相隔約 2.5 小時，中間桌面上的視窗配置不完全相同。

### 端到端延遲對照（同一套 latency-*.py，1080p）

| 項目 | 原版 中位數（p10–p90，最大）／樣本 | 自訂版 中位數（p10–p90，最大）／樣本 |
|---|---|---|
| 畫面路徑，輕負載 60 秒 | 87 ms（76–101，144）／1412 | 73 ms（57–88，113）／1722 |
| 輕負載時 Windows 端畫面更新率 | 23.5 次／秒 | 28.7 次／秒 |
| 畫面路徑，60 Hz 負載 30 秒 | 82 ms（67–97，125）／675 | 82 ms（68–92，114）／853 |
| 負載時 Windows 端畫面更新率 | 22.5 次／秒 | 28.4 次／秒 |
| 點擊：Windows 按下 → Jetson 收到 | 4 ms（2–10，20）／12 | 8 ms（4–21，21）／6 |
| 點擊：Jetson 畫完 → Windows 看得到 | 98 ms（75–132，134）／12 | 70 ms（63–85，85）／6 |
| 點擊全程 | 114 ms（83–135，136）／12 | 81 ms（67–108，108）／6 |

原版點擊改用 left_mouse_down／up 送出，12 次全數被 Windows 端輪詢記到；自訂版當時用 left_click，只記到 6 次。每筆讀值含 0–16 ms 取樣誤差。

結論：1080p 下軟體編碼跟不上 30 fps 節奏（--server 超過一顆核心），硬體編碼讓 FPS 由約 21 升到 28、程序 CPU 降 66%、整機忙碌降 28%。延遲方面，點擊全程中位數由 114 ms 降到 81 ms、輕負載畫面路徑由 87 ms 降到 73 ms；負載下的畫面路徑中位數兩版相同（82 ms）。兩版的延遲都在約 70–140 ms 之間，不足以解釋「很嚴重」的延遲感受；真實應用程式在 Nano 上的反應時間與記憶體換頁未納入這組量測。

原始資料：logs/measure-original-1080p-230842.jsonl、logs/latency-video-1080p-original.json、logs/latency-click-1080p-original.json、logs/latency-video-1080p-original-loaded.json、logs/latency-target-orig1.log 至 orig3.log。

## 拖曳視窗延遲（scripts/drag-*.py，2026-12-04，原版 1.2.0、1080p、LXDE／Openbox／compton --backend glx）

三種拖法，拖的都是同一個 300×200 的洋紅測試視窗。Windows 端探針追蹤 RustDesk 畫面裡視窗中心的位置，Jetson 端記錄指標位置與 X 回報的視窗位置。

| 拖法 | 輸入（Windows 游標 → Jetson 指標） | 視窗管理員（指標 → 視窗定位） | 回傳（視窗定位 → Windows 看到） | 全程 |
|---|---|---|---|---|
| Jetson 本機 XTest 等速 400 px/s，18 秒 | 不適用 | 中位數 18 ms（16–26，最大 32；734 筆） | — | 中位數 96 ms（79–113，最大 140；272 筆） |
| 從 Windows 經 RustDesk 逐步拖（每步停 1.5 秒，11 步） | −4 ms（−17 至 7，受 Windows 端約 13 ms 取樣限制） | 1 ms（0–2） | 105 ms（74–135） | 103 ms（68–135） |
| 使用者親手連續拖（約 19 秒） | 持續累積，見下 | 0 ms（70 個視窗，最大 10） | 未能可靠估計（樣本不足） | 由輸入排隊主導 |

### 親手拖曳：滑鼠移動事件排隊

logs/dragstep-original-hand.json 與 .log。Jetson 指標完整重播了 Windows 游標的路徑（45 個折返點的 x 座標逐一相符，誤差 ≤ 2 px），但時間越拖越落後。以下時間以 Jetson 回報左鍵按住起算：

| 折返點 x | Windows 游標到達 | Jetson 指標到達 | 落後 |
|---:|---:|---:|---:|
| 953 | 0.8 s | 1.8 s | 1.0 s |
| 356 | 1.9 s | 4.1 s | 2.2 s |
| 1300 | 4.5 s | 7.8 s | 3.3 s |
| 220 | 7.3 s | 11.9 s | 4.6 s |
| 1145 | 8.8 s | 15.3 s | 6.5 s |
| 1090 | 10.1 s | 19.1 s | 9.0 s |
| 1121 | 11.4 s | 23.1 s | 11.7 s |
| 1042 | 12.9 s | 27.9 s | 15.0 s |
| 439 | 14.1 s | 31.6 s | 17.5 s |

Windows 游標在 18.7 秒停止移動，Jetson 指標繼續動到約 32 秒。拖曳期間 Jetson 指標每秒約 120–150 次位置變化（每步中位數 3 px），視窗管理員每次都立即跟上。探針對 Windows 游標的取樣率只有約 118 次／秒，所以滑鼠實際送出的事件率未量到，只知道高於 Jetson 的消化速度。

原始碼對照（src/server/input_service.rs，1.2.0）：每個 MOUSE_TYPE_MOVE 事件依序執行 active_mouse_（先讀一次游標位置，不符時最多重試 10 次）再呼叫 xdo_move_mouse，逐一處理、不合併、不丟棄。這條路徑自訂版沒有改動，硬體編碼不影響它。

結論：使用者回報的「拖曳視窗延遲很嚴重」主要來自滑鼠移動事件在 Jetson 端排隊，連續拖 14 秒可累積到 17.5 秒落後；畫面回傳的約 100 ms 與視窗管理員／compton 都不是主因。此項只量了一次親手拖曳、只量原版；自訂版使用相同輸入程式碼，未另行實測。

## 滑鼠移動合併修正後的親手拖曳（2026-12-04）

自訂版加上 patches/mouse-coalesce.patch（硬體 VP8 加滑鼠移動合併，SHA-256 開頭 bdb6c508），1080p，Windows 原版客戶端 1.5.3，使用者親手在 Jetson 桌面拖曳約 3 分鐘內的數段。記錄方式同前（drag-step-probe.py，只記錄不注入），以 scripts/drag-burst-analyze.py 分析；同一支程式重算昨天原版的記錄作對照。

| 指標 | 原版（original-hand） | 合併版（coalesce-hand） |
|---|---:|---:|
| 游標→Jetson 指標落後（2 秒視窗相關法，中位數） | 1130 ms（搜尋上限 3000 ms，25 個視窗，p90 已頂到上限） | 10 ms（86 個視窗，p90 20 ms） |
| 游標停止後 Jetson 指標還在動多久 | 最長一段 16.4 秒的拖曳之後 18.1 秒 | 約 0（按住左鍵的兩段為 −2、−5 ms） |

限制：兩次不是同一套動作。原版是一段 16 秒的連續拖曳，合併版最長一段 6.4 秒、左鍵按住比例約一半，且這次沒拖到洋紅測試視窗，所以沒有「Windows 上看到視窗到位」的數據。量測時 NoMachine 10.2.3 的服務已安裝並在背景閒置。分段配對法在段落對不上時會出現負值，結論以相關法為準。使用者主觀回報「變跟手很多」。

## H.264／H.265 硬體後端：獨立管線與介面測試（2026-12-04）

獨立管線（scripts/h26x-bitrate-test.py，720p 雜訊畫面，PLAYING 中把 bitrate 由 8 Mbps 設為 1 Mbps）：

| 編碼器 | 改之前 | 改之後 | 判定 |
|---|---:|---:|---|
| nvv4l2h264enc | 7.6–8.0 Mbit/s | 4.6 Mbit/s | 生效（雜訊畫面壓不到 1 Mbps） |
| nvv4l2h265enc | 7.1 Mbit/s | 2.4–2.8 Mbit/s | 生效 |
| nvv4l2vp8enc | 27.2 Mbit/s | 27.2 Mbit/s | 不生效 |

三者輸出緩衝區都沒有可用的關鍵幀旗標（第一幀也標成 delta），後端改以解析 NAL 類型判斷。

RustDesk 介面（scripts/verify_h26x.rs 經 Encoder::new，每組 90 幀、第 45 幀由 8000 改 1000 kbit/s）：

| 編碼器 | 解析度 | 改前實際 | 改後實際 | 最慢單幀 | 軟體解碼 |
|---|---|---:|---:|---:|---|
| H.264 | 1280×720 | 8079 kbit/s | 2030 | 11 ms | 90/90 幀 |
| H.264 | 1920×1080 | 7844 | 3086 | 21 ms | 90/90 幀 |
| H.265 | 1280×720 | 7956 | 1531 | 10 ms | 90/90 幀 |
| H.265 | 1920×1080 | 8372 | 2177 | 20 ms | 90/90 幀 |

每幀一個輸出、PTS 相符、只有第一幀是關鍵幀、編碼期間持有 /dev/nvhost-msenc、結束後釋放。1270×720（寬度非 8 的倍數）回傳可用的 VP8 編碼器，協商結果改為 VP8，之後不再宣告 H.264／H.265。解碼以 Jetson 上的 avdec_h264／avdec_h265 計數。測試畫面為移動色塊加少量雜訊，1000 kbit/s 壓不到屬預期；以上不代表真實連線表現。

## H.264／H.265 真實連線與 1080p 同場對照（2026-12-04）

自訂版（硬體 VP8、滑鼠合併、H.264／H.265 後端，SHA-256 開頭 a526a23e）經 switch-test.sh 暫時部署。Windows 原版客戶端 1.5.3 的「編解碼器」選單出現 H264、H265；分別選取後畫面正常，品質監測的 Codec 依序顯示 H264、H265、VP8。整段連線中 --server 持有 3 個 /dev/nvhost-msenc FD（evidence.log 連續 180 筆）。

同一條連線依序切換三種格式，各跑一輪 measure.sh（桌面 1920×1080、60 Hz 負載 60 秒、52 個 1 秒樣本；FPS 為品質監測每 6 秒一次、共 7 次讀值；Target Bitrate 5184 kb、4:2:0）：

| 格式 | FPS 平均（讀值） | --server 佔單核 | 整機忙碌 | RSS |
|---|---:|---:|---:|---:|
| H.264 硬體 | 24.6（24 22 25 24 27 26 24） | 40.1%（最大 44.9） | 47.7% | 95 MiB |
| H.265 硬體 | 26.0（28 23 26 27 25 29 24） | 40.8%（最大 46.9） | 48.1% | 97 MiB |
| VP8 硬體 | 27.0（28 27 26 25 27 27 29） | 41.6%（最大 44.0） | 47.2% | 100 MiB |

三者 CPU 相同，FPS 差距在單輪讀值的波動範圍內，不能據此排名。客戶端顯示的傳輸速率三者都約 370–510 kB/s。未量測：H.264／H.265 的端到端延遲、Windows 端解碼的 CPU／GPU 用量、畫質比較、網路變差時即時調碼率的實際效果、長時間穩定度。量測時 xrdp 服務已安裝並閒置。

## 關閉 compton 的影響（2026-12-04）

Jetson 的 LXDE 桌面預設由 /etc/xdg/autostart/nvlxde-compton.desktop 啟動 `compton --backend glx -b`。同一條連線（自訂版 a526a23e、H.265 硬體、1920×1080、Target Bitrate 5184 kb），先結束 compton 量兩輪，再以相同指令啟動 compton 量一輪；每輪 measure.sh 60 Hz 負載 60 秒、52 個 1 秒樣本。Xorg／compton 的 CPU 取負載中段 40 秒的 /proc stat 差值。桌面上另有一個使用者開著的 Chromium 視窗，三輪相同。

| 狀態 | FPS 平均（讀值） | --server 佔單核 | Xorg | compton | 整機忙碌 |
|---|---:|---:|---:|---:|---:|
| compton 關（第 1 輪） | 未讀到（客戶端視窗當時最小化） | 48.2% | 31% | 0 | 37.5% |
| compton 關（第 2 輪） | 34.1（33 35 34 34 35 35 33） | 48.3% | 31% | 0 | 37.3% |
| compton 開 | 26.0（27 23 28 25 25 29 25） | 40.3% | 47% | 24% | 48.9% |

關閉後 FPS 由 26.0 升到 34.1（+31%），整機忙碌由 48.9% 降到 37.3%（−24%）；--server 的 CPU 上升是因為編碼的幀變多。FPS 各只有一輪讀值。未量測：關閉後的端到端延遲與拖曳表現、畫面撕裂等視覺副作用。量測後 compton 已重新啟動，系統設定未更動。

## compton 後端對照：關閉／xrender／glx（2026-12-04）

關閉 compton 後，使用者回報把其他視窗拖過 RustDesk 的連線管理視窗（官方 1.2.0 的 Flutter 介面）時，該視窗範圍內會留下一條條殘影，停手後才補畫；Chromium 與檔案管理員互相交疊沒有這個現象。沒有合成器時，被露出的區域要由視窗自己重畫，而這個視窗重畫跟不上拖曳。

JetPack 預設的 `compton --backend glx -b` 沒有設定檔，也沒有開陰影或淡入淡出，差別只在後端。同一條連線（自訂版 a526a23e、H.265 硬體、1920×1080、Target Bitrate 5184 kb）依序量四輪；每輪 measure.sh 60 Hz 負載 60 秒、52 個 1 秒樣本，Xorg／compton 的 CPU 取負載中段 40 秒的 /proc stat 差值（佔單核）。

| 狀態 | FPS 平均（讀值） | --server 佔單核 | Xorg | compton | 整機忙碌 |
|---|---:|---:|---:|---:|---:|
| 關閉 | 約 34–35（截圖解析度不足，讀值不可靠） | 48.6% | 30% | 0 | 35.5% |
| `--backend xrender`（第 1 輪） | 34.0（34 35 34 34 33 35 34 33） | 49.0% | 35% | 3% | 37.5% |
| `--backend glx`（預設） | 29.1（31 28 30 29 29 30 30 26） | 44.3% | 44% | 39% | 48.5% |
| `--backend xrender`（第 2 輪） | 34.0（34 34 34 33 35 33 35 34） | 48.7% | 34% | 3% | 37.2% |

xrender 後端的 FPS 與整機忙碌率和關閉 compton 相當，compton 本身只佔約 3%；glx 後端的 FPS 低約 14%，整機忙碌率高約 11 個百分點。使用者在 xrender 後端下重做同樣的拖曳，回報殘影消失，延遲可接受，畫面撕裂不明顯。因此建議由「關閉 compton」改為「改用 xrender 後端」。

本次 glx 的讀值（29.1）高於上一節同樣設定的 26.0，兩次的桌面內容與開機後經過時間不同，不宜跨節比較。限制：一台機器、一種負載；glx 與關閉各只有一輪；殘影、延遲與撕裂是使用者目視，沒有儀器量測。使用者層級的自動啟動覆寫（`~/.config/autostart/nvlxde-compton.desktop`）改成 xrender 指令後，經一次重開機與重新登入確認：compton 以 `--backend xrender` 啟動。原始記錄：logs/measure-h265-1080p-ab-*.jsonl。

## 介面中文缺字（2026-12-04）

現象：連線管理視窗與主視窗的中文全部顯示成方塊，英文與數字正常。系統語系 zh_TW.UTF-8，已安裝 Noto Sans CJK 與 Droid Sans Fallback，fontconfig 能為中文字找到字型。

定位：
- 以使用者桌面的正常環境、以及模擬服務經 sudo 啟動的環境，各啟動一次官方 1.2.0 主視窗並截圖，兩者都是方塊，排除環境變數。
- 以 FONTCONFIG_FILE 排除 Noto CJK、讓 fontconfig 改回傳 Droid Sans Fallback，畫面不變，表示引擎不經 fontconfig 找字。
- libflutter_linux_gtk.so（1.2.0 與 1.5.3 的 ARM64 安裝包皆同）沒有任何 Fc* 未定義符號，內含 /usr/share/fonts/ 字串，即 Skia 的自訂目錄字型管理；它不實作逐字備援。libapp.so 內的字型清單為 Roboto、Ubuntu、Cantarell、DejaVu Sans、Liberation Sans、Arial，此機已裝的 Ubuntu、DejaVu Sans、Liberation Sans 都沒有中文字。1.2.0 與 1.5.3 的 flutter/lib 均未設定 fontFamilyFallback。

修正：scripts/make-cjk-font.py 把 NotoSansCJK-Regular/Bold.ttc 中的 Noto Sans CJK TC 另存為家族名 Cantarell 的 OTF，scripts/install-cjk-font.sh 裝到 /usr/share/fonts/opentype/rustdesk-cjk/。先在使用者層級的 mount namespace 內讓官方主視窗看見這兩個檔案，中文正常顯示、英文外觀不變；正式安裝後在一般環境下重開主視窗，結果相同。連線管理視窗待使用者重連確認。RustDesk 依 zh_TW 語系選出的介面文字是簡體，與字型無關。

## 連線管理視窗的介面語言（2026-12-04，0.1.1）

現象：使用者設定檔加入 `lang = 'zh-tw'` 後，主視窗是繁體，連線管理視窗仍是簡體。--cm 程序的環境為 HOME=/root（Ubuntu 18.04 的 sudo 1.8.21 沿用服務的 HOME），以使用者身分執行時讀不到 /root/.config/rustdesk，只好依語系自行判斷。另：開著的主視窗關閉時會把記憶體中的設定整份寫回，蓋掉期間對設定檔的修改，修改前要先關閉主視窗。

修正：patches/cm-home.patch 讓 run_as_user 啟動 --cm 時加 `sudo -H`。0f62dc28 永久安裝後重連，--cm 程序為 `sudo -H ... --cm`、環境 HOME 為使用者家目錄，使用者確認連線管理視窗為繁體。

## 開程式時遠端滑鼠消失（2026-12-04，0.1.2）

現象：使用者錄影中，Jetson 負載升高時遠端畫面的滑鼠會消失一下。在 Jetson 上每 20 ms 以 XFixesGetCursorImage 記錄游標，使用者連續開啟 Chromium，每次點下後都記到 `serial=0 1x1 opaque=0 name=left_ptr_watch`，約 1.5 秒後換回 `serial=5 24x24 name=left_ptr`。DMZ-White 主題的 left_ptr_watch（忙碌的箭頭加轉圈）是動畫游標，X 伺服器對 XFixes 只回報動畫的容器游標：serial 0、1×1、全透明。RustDesk 把它當成新游標送出，客戶端就畫出一個看不見的游標。負載升高與滑鼠消失同時出現，是因為兩者都來自開程式；Jetson 本機螢幕上的轉圈游標正常。上游 1.5.3 的 X11 get_cursor 寫法相同。

修正：patches/cursor-anim.patch。serial 為 0 時，依 XFixes 給的游標名稱，以執行時載入的 libXcursor 從目前的游標主題讀出各格（XcursorGetTheme／XcursorGetDefaultSize 在此機為 DMZ-White、18；left_ptr_watch 為 31 格、每格 30 ms、24×24，熱點 6,4），依游標出現後經過的時間選格，以 2^52 以上的合成 id 送出，客戶端照常快取。每個游標名稱只讀一次主題檔；讀不到時保留前一個游標形狀，不再送出透明游標。

驗證：c8dc6c02 永久安裝後，使用者重連並反覆開啟 Chromium，確認遠端顯示箭頭加轉圈，滑鼠不再消失。限制：只在一台機器、DMZ-White 主題上驗證；動畫的實際格率受游標輪詢週期（33 ms）限制；沒有 libXcursor 或主題中沒有該名稱時的退回路徑沒有實測。
