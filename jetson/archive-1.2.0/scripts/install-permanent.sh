#!/bin/bash
# Make a tested RustDesk build the one rustdesk.service starts at every boot.
# Usage (root): install-permanent.sh <staged-binary> <expected-sha256>
#
# Nothing from the official package is overwritten: /usr/bin/rustdesk,
# /usr/lib/rustdesk and the stock unit file stay as installed, and the
# configuration (ID, password, server, key) is not touched. This script adds
#   /opt/rustdesk-jetson/rustdesk        the build (previous one kept as .prev)
#   /opt/rustdesk-jetson/rustdesk.sha256 its checksum
#   /opt/rustdesk-jetson/launch.sh       starts the build if the checksum still
#                                        matches, otherwise the official binary
#   /etc/systemd/system/rustdesk.service.d/jetson.conf   the drop-in
# Run it again with another binary to upgrade. Undo with uninstall-permanent.sh.
set -eu
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }
src=$(realpath "${1:?staged binary}"); want=${2:?sha256}
d=/opt/rustdesk-jetson
o=/etc/systemd/system/rustdesk.service.d
official=/usr/lib/rustdesk/rustdesk
[ -x "$official" ] || { echo "official RustDesk not found at $official"; exit 1; }
echo "$want  $src" | sha256sum -c -

fingerprint() {  # hashes only; no secret leaves /root
    for f in /root/.config/rustdesk/RustDesk.toml /root/.config/rustdesk/RustDesk2.toml; do
        grep -E "^(id|password|salt|key_pair|custom-rendezvous-server|key|relay-server|api-server) *=" "$f" 2>/dev/null \
            | sort | sha256sum | sed "s|-|$(basename "$f")|"
    done
}
before=$(fingerprint)

install -d -m 755 -o root -g root "$d"
[ ! -e "$d/rustdesk" ] || cp -p "$d/rustdesk" "$d/rustdesk.prev"
install -m 755 -o root -g root "$src" "$d/rustdesk.new"
echo "$want  $d/rustdesk.new" | sha256sum -c -
mv "$d/rustdesk.new" "$d/rustdesk"
echo "$want  $d/rustdesk" > "$d/rustdesk.sha256"
cat > "$d/launch.sh" <<'LAUNCH'
#!/bin/bash
# Started by rustdesk.service. Falls back to the official binary if the
# installed build is missing or no longer matches its recorded checksum.
d=/opt/rustdesk-jetson
if sha256sum -c --status "$d/rustdesk.sha256" 2>/dev/null; then
    export RUSTDESK_CM_EXE=/usr/lib/rustdesk/rustdesk
    exec "$d/rustdesk" --service
fi
echo "rustdesk-jetson: checksum mismatch or missing build, starting the official binary" >&2
exec /usr/bin/rustdesk --service
LAUNCH
chmod 755 "$d/launch.sh"

install -d -m 755 "$o"
cat > "$o/jetson.conf" <<CONF
[Service]
ExecStart=
ExecStart=$d/launch.sh
CONF
# A temporary test override (switch-test.sh) would take precedence; remove it.
rm -f /run/systemd/system/rustdesk.service.d/jetson-test.conf
rmdir /run/systemd/system/rustdesk.service.d 2>/dev/null || true
systemctl daemon-reload
systemctl restart rustdesk.service

sleep 8
echo "active:  $(systemctl is-active rustdesk.service)"
echo "enabled: $(systemctl is-enabled rustdesk.service)"
systemctl show -p ExecStart rustdesk.service | grep -o "path=[^ ]*"
for p in $(pgrep -f "rustdesk +--service"); do echo "service exe: $(readlink /proc/$p/exe)"; done
if [ "$before" = "$(fingerprint)" ]; then echo "identity: UNCHANGED"; else echo "identity: CHANGED"; fi
echo "installed; survives reboot. Undo: uninstall-permanent.sh"
