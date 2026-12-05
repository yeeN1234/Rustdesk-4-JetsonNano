#!/bin/bash
# Temporarily run a test RustDesk build under the stock rustdesk.service.
# Usage (root): switch-test.sh <staged-binary> <expected-sha256>
# Everything it creates lives under /run (tmpfs): a reboot alone reverts it.
# Undo with rollback-test.sh.
set -eu
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }
src=$(realpath "${1:?staged binary}"); want=${2:?sha256}
d=/run/rustdesk-test
o=/run/systemd/system/rustdesk.service.d
[ ! -e "$o/jetson-test.conf" ] || { echo "override already present; run rollback-test.sh first"; exit 1; }
echo "$want  $src" | sha256sum -c -
install -d -m 755 "$d"
install -m 755 -o root -g root "$src" "$d/rustdesk"
echo "$want  $d/rustdesk" | sha256sum -c -

fingerprint() {  # hashes only; no secret leaves /root
    for f in /root/.config/rustdesk/RustDesk.toml /root/.config/rustdesk/RustDesk2.toml; do
        grep -E "^(id|password|salt|key_pair|custom-rendezvous-server|key|relay-server|api-server) *=" "$f" 2>/dev/null \
            | sort | sha256sum | sed "s|-|$(basename "$f")|"
    done
}
[ -e "$d/identity.before" ] || fingerprint > "$d/identity.before"

install -d -m 755 "$o"
cat > "$o/jetson-test.conf" <<CONF
[Service]
Environment=RUSTDESK_CM_EXE=/usr/lib/rustdesk/rustdesk
ExecStart=
ExecStart=$d/rustdesk --service
CONF
systemctl daemon-reload
systemctl restart rustdesk.service

# Evidence watcher: every 2 s, record which --server is running and whether it
# holds the Tegra encoder device. Ends when the override is removed or after 3 h.
nohup setsid bash -c '
end=$(( $(date +%s) + 10800 ))
while [ -e "'"$o"'/jetson-test.conf" ] && [ "$(date +%s)" -lt "$end" ]; do
    for p in $(pgrep -f "rustdesk +--server"); do
        exe=$(readlink /proc/$p/exe 2>/dev/null) || continue
        n=$(ls -l /proc/$p/fd 2>/dev/null | grep -c nvhost-msenc)
        echo "$(date +%T) pid=$p exe=$exe msenc_fds=$n"
    done
    sleep 2
done' > "$d/evidence.log" 2>&1 < /dev/null &
chmod 644 "$d/evidence.log" 2>/dev/null || true

sleep 8
systemctl is-active rustdesk.service
systemctl show -p ExecStart rustdesk.service | grep -o "path=[^ ]*"
ps -eo pid,user,args | grep "[r]ustdesk --" || true
echo "switched; evidence: $d/evidence.log"
