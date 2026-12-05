#!/bin/bash
# Undo switch-test.sh: remove only the /run override and restart the stock service.
set -eu
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }
d=/run/rustdesk-test
o=/run/systemd/system/rustdesk.service.d
rm -f "$o/jetson-test.conf"
rmdir "$o" 2>/dev/null || true
systemctl daemon-reload
systemctl restart rustdesk.service
sleep 8
echo "active:  $(systemctl is-active rustdesk.service)"
echo "enabled: $(systemctl is-enabled rustdesk.service)"
systemctl show -p ExecStart rustdesk.service | grep -o "path=[^ ]*"
ps -eo pid,user,args | grep "[r]ustdesk --" || true
for p in $(pgrep -f "rustdesk +--server"); do echo "server exe: $(readlink /proc/$p/exe)"; done
if [ -e "$d/identity.before" ]; then
    for f in /root/.config/rustdesk/RustDesk.toml /root/.config/rustdesk/RustDesk2.toml; do
        grep -E "^(id|password|salt|key_pair|custom-rendezvous-server|key|relay-server|api-server) *=" "$f" 2>/dev/null \
            | sort | sha256sum | sed "s|-|$(basename "$f")|"
    done > "$d/identity.after"
    if cmp -s "$d/identity.before" "$d/identity.after"; then echo "identity: UNCHANGED"; else echo "identity: CHANGED"; fi
fi
rm -f "$d/rustdesk"
