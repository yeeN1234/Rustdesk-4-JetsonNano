#!/bin/bash
# Install the fonts made by make-cjk-font.py where RustDesk's Flutter UI looks
# for fonts. Usage (root): install-cjk-font.sh <dir-with-the-two-otf-files>
# Undo: rm -r /usr/share/fonts/opentype/rustdesk-cjk && fc-cache -f
set -eu
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }
src=$(realpath "${1:?directory with Cantarell-CJK-*.otf}")
dst=/usr/share/fonts/opentype/rustdesk-cjk
if fc-list : family file | grep -i "cantarell" | grep -v "^$dst/" | grep -q .; then
    echo "a real Cantarell font is installed; not overriding it"; exit 1
fi
install -d -m 755 "$dst"
install -m 644 "$src/Cantarell-CJK-Regular.otf" "$src/Cantarell-CJK-Bold.otf" "$dst/"
fc-cache -f "$dst"
ls -l "$dst"
echo "installed; restart the RustDesk UI (reconnect, or close and reopen the main window)"
