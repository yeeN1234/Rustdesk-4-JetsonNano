#!/bin/bash
# Undo install-permanent.sh: remove the drop-in so rustdesk.service starts the
# official binary again. The files under /opt/rustdesk-jetson are left in place.
set -eu
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }
o=/etc/systemd/system/rustdesk.service.d
rm -f "$o/jetson.conf"
rmdir "$o" 2>/dev/null || true
systemctl daemon-reload
systemctl restart rustdesk.service
sleep 8
echo "active:  $(systemctl is-active rustdesk.service)"
echo "enabled: $(systemctl is-enabled rustdesk.service)"
systemctl show -p ExecStart rustdesk.service | grep -o "path=[^ ]*"
for p in $(pgrep -f "rustdesk +--service"); do echo "service exe: $(readlink /proc/$p/exe)"; done
echo "uninstalled; /opt/rustdesk-jetson kept"
