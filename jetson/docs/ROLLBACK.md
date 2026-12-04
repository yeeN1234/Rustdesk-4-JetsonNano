# 回復資產

Jetson 私有目錄 /home/user/rustdesk-packages-P7QSZk 已保存 [官方 1.2.0 ARM64 deb](https://github.com/rustdesk/rustdesk/releases/tag/1.2.0)。下載檔 SHA-256 為 f5ac03df0ccb4e4b77b3dd71e63c4fcfe44d4a9b961df11e708a2e8fdd8332c0。此舊版 release API 未提供 digest。

從該 deb 解出的 usr/lib/rustdesk/rustdesk 與已安裝執行檔的 SHA-256 相同（c3c23190f36a587cd62853bf73551d78cb9a636038393928a69cc3d966671c5d）。

使用者設定及服務快照位置見 PLAN.md。升級之前仍須保存 root 設定、檢查套件維護腳本並驗證還原流程。尚未在正式服務上演練降版。
## 正式服務測試前備份已完成

2026-12-03，使用者在 Jetson 互動終端以 sudo 執行 scripts/backup-service.sh，回報 config-and-unit.tgz: OK，備份位於 /root/rustdesk-before-test-A9mZafEn。腳本以 0700 目錄及 umask 077 保存 root 與 user 設定、服務定義及存在的覆寫，並驗證 gzip、tar 目錄與 SHA-256。使用者回報的是備份建立與完整性檢查；還原演練尚待進行。
## 測試服務的切換限制

實機正式單元以 /usr/bin/rustdesk --service 啟動。1.2.0 的 src/platform/linux.rs 包含清理由其他程序啟動之 rustdesk --server 的邏輯。因此在相同主機命名空間同時啟動兩個 --service 有中斷正式工作階段的風險。編解碼介面測試可與正式服務並行；切換整個服務時應限定在備份與獨立執行測試完成後的測試時段。

暫時切換若採用 systemd 的 /run/systemd/system/rustdesk.service.d 專用 ExecStart 覆寫，應先記錄新建覆寫的完整路徑。回復時僅移除此專用覆寫，執行 systemctl daemon-reload，再透過 SSH 重新啟動 rustdesk.service。核對啟動路徑回到 /usr/bin/rustdesk、服務 active、開機 enabled，以及 Windows 客戶端連線與固定密碼。這是待演練的回復步驟；目前尚未安裝覆寫。
## 暫時切換與回復腳本（已備妥，待使用者以 sudo 執行）

scripts/switch-test.sh 與 scripts/rollback-test.sh 已放到 Jetson 的 ~/rustdesk-test/，bash -n 語法檢查通過。

switch-test.sh <執行檔> <SHA-256>：核對雜湊後把執行檔複製到 /run/rustdesk-test/rustdesk（root 擁有），建立 /run/systemd/system/rustdesk.service.d/jetson-test.conf（清空並改寫 ExecStart，設定 RUSTDESK_CM_EXE=/usr/lib/rustdesk/rustdesk），daemon-reload 後重啟 rustdesk.service。同時把 root 設定中 id、password、salt、key_pair、custom-rendezvous-server、key、relay-server、api-server 各行的雜湊寫入 /run/rustdesk-test/identity.before（只存雜湊），並啟動最長 3 小時的記錄程序，每 2 秒把 --server 的 PID、執行檔路徑與持有 /dev/nvhost-msenc 的 FD 數寫入 /run/rustdesk-test/evidence.log。

rollback-test.sh：只移除上述覆寫檔，daemon-reload、重啟服務，列出 is-active、is-enabled、ExecStart 路徑與 --server 的實際執行檔，並比對 identity.before／identity.after。

所有新增檔案都在 tmpfs 的 /run 下，未改動 /usr/bin/rustdesk、/usr/lib/rustdesk 或 /usr/lib/systemd/system/rustdesk.service；即使未執行回復腳本，重開機後也會回到原版。此節為設計與待演練狀態，實際演練結果另記。
## 回復演練結果（2026-12-03 20:19）

debug 測試版經覆寫運行約 2.5 小時後，使用者以 sudo 執行 rollback-test.sh。之後由一般帳號查核：

- `systemctl show -p ExecStart` 回報 path=/usr/bin/rustdesk，/run/systemd/system/rustdesk.service.d/ 已無覆寫。
- `systemctl is-active` 為 active，`is-enabled` 為 enabled。
- 程序為 /usr/bin/rustdesk --service 與 /usr/lib/rustdesk/rustdesk --server（官方 1.2.0）。
- identity.before 與 identity.after 逐位元組相同：root 設定的 id、password、salt、key_pair、custom-rendezvous-server、key、relay-server、api-server 各行雜湊未變。
- Windows 原版客戶端以同一 ID 與已儲存的固定密碼重新連上原版服務。服務重啟後約 30 秒內 ID Server 回報稍候再試，註冊完成後連線成功。

## 第二次回復（2026-12-03 23:02）

使用者執行 rollback-test.sh 後輸出：active、enabled、path=/usr/bin/rustdesk、`31484 root /usr/bin/rustdesk --service`、identity: UNCHANGED。隨後由一般帳號查證：/run/systemd/system/rustdesk.service.d 已不存在、/run/rustdesk-test 只剩 evidence.log 與 identity 檔、--service 於 23:02:50 啟動、--server 為 /usr/lib/rustdesk/rustdesk 且未持有 /dev/nvhost-msenc。回復後約 30 秒內第一次連線出現「無法透過 ID 伺服器連線」，等待註冊完成後 Windows 原版客戶端以同一 ID 與已存密碼連線成功。目前 Jetson 執行的是原版。

## 永久安裝（2026-12-04）

scripts/install-permanent.sh 把執行檔裝到 /opt/rustdesk-jetson/rustdesk，並以 /etc/systemd/system/rustdesk.service.d/jetson.conf 讓服務改跑 /opt/rustdesk-jetson/launch.sh；啟動器核對 SHA-256 後才執行自訂版，否則執行 /usr/bin/rustdesk。官方套件的檔案與 /root/.config/rustdesk 均未更動。回復：scripts/uninstall-permanent.sh 只移除 drop-in，/opt/rustdesk-jetson 保留。

實測：安裝 a526a23e 後服務為 active，--service 與 --server 皆為 /opt/rustdesk-jetson/rustdesk；重開機一次後，開機 5 秒內服務自動以同一路徑啟動，約 38 秒後 --server 啟動。未驗證：雜湊不符時的回退路徑（未實際觸發）、uninstall-permanent.sh（未執行過）、官方套件升級後 drop-in 是否仍有效。
