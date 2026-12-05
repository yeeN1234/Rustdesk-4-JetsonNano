#!/bin/bash
set -euo pipefail
umask 077
[[ $(id -u) == 0 ]] || { echo 'Run with sudo from an interactive terminal.' >&2; exit 1; }
dest=$(mktemp -d /root/rustdesk-before-test-XXXXXXXX)
paths=(root/.config/rustdesk home/${SUDO_USER:?run with sudo}/.config/rustdesk)
unit=$(systemctl show -p FragmentPath --value rustdesk.service)
[[ -f "$unit" ]] || exit 1
paths+=("${unit#/}")
for path in etc/rustdesk etc/systemd/system/rustdesk.service etc/systemd/system/rustdesk.service.d; do
    if [[ -e "/$path" || -L "/$path" ]]; then paths+=("$path"); fi
done
tar --acls --xattrs --numeric-owner -czf "$dest/config-and-unit.tgz" -C / "${paths[@]}"
gzip -t "$dest/config-and-unit.tgz"
tar -tzf "$dest/config-and-unit.tgz" >/dev/null
systemctl cat rustdesk > "$dest/effective-unit.txt"
systemctl is-enabled rustdesk > "$dest/enabled.txt"
dpkg-query -W rustdesk > "$dest/package.txt"
(cd "$dest" && sha256sum config-and-unit.tgz > SHA256SUMS && sha256sum -c SHA256SUMS)
printf 'Verified private backup: %s\n' "$dest"
