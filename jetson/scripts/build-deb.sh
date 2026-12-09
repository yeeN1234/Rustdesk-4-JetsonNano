#!/bin/bash
# 由官方 RustDesk arm64 安裝包加上為 Jetson 編譯的 librustdesk.so，做出 Jetson Nano 用的 .deb。
#
# 用法：build-deb.sh <官方.deb> <liblibrustdesk.so> <版本> [輸出目錄]
# 例：  build-deb.sh rustdesk-1.5.3-aarch64.deb target/release/liblibrustdesk.so 1.5.3-nano.0.2.1 out
#
# 只換掉 usr/share/rustdesk/lib/librustdesk.so、改寫 control，其餘檔案沿用官方安裝包；
# 安裝腳本也沿用，只改 prerm、preinst、postinst 共四行，收掉升級時多餘的訊息。
# 不會放入任何設定檔或伺服器金鑰。需要 dpkg-deb 1.19 以上（Ubuntu 18.04 即可）。
set -euo pipefail

if [ $# -lt 3 ]; then
    sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
fi
official=$1
lib=$2
version=$3
out=${4:-.}

case $version in
    [0-9]*.[0-9]*.[0-9]*-nano.[0-9]*.[0-9]*.[0-9]*) ;;
    *) echo "版本格式應為 <官方版本>-nano.<大>.<中>.<小>，例如 1.5.3-nano.0.2.1" >&2; exit 2 ;;
esac
upstream=${version%%-nano.*}

file "$lib" | grep -q 'ELF 64-bit LSB shared object, ARM aarch64' || { echo "$lib 不是 aarch64 共享函式庫" >&2; exit 1; }
if objdump -T "$lib" 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1 | grep -qv -E '^GLIBC_2\.(1[0-9]|2[0-7])$'; then
    echo "$lib 需要比 2.27 新的 GLIBC，Ubuntu 18.04 無法載入" >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root

dpkg-deb -x "$official" "$root"
dpkg-deb -e "$official" "$root/DEBIAN"
grep -q "^Version: $upstream\$" "$root/DEBIAN/control" || { echo "官方安裝包不是 $upstream 版" >&2; exit 1; }

# 官方 prerm 會刪兩個位置的服務檔，但 postinst 只裝到 /usr/lib/systemd/system；
# 另一個位置沒有檔案時 rm 會印「cannot remove」，改用 rm -f。
svc='/etc/systemd/system/rustdesk.service /usr/lib/systemd/system/rustdesk.service'
sed -i "s#^\([[:space:]]*\)rm $svc || true\$#\1rm -f $svc || true#" "$root/DEBIAN/prerm"
grep -q "rm -f $svc" "$root/DEBIAN/prerm" || { echo "官方 prerm 的內容和預期不同，未能改成 rm -f" >&2; exit 1; }

# 升級時舊版的 prerm 已停止服務並刪掉服務檔，preinst 再停一次會印
# 「Failed to stop rustdesk.service: Unit rustdesk.service not loaded」；照樣執行，只把訊息收掉。
sed -i 's#^\([[:space:]]*\)service rustdesk stop || true$#\1service rustdesk stop >/dev/null 2>\&1 || true#' "$root/DEBIAN/preinst"
grep -q 'service rustdesk stop >/dev/null 2>&1 || true' "$root/DEBIAN/preinst" || { echo "官方 preinst 的內容和預期不同，未能收掉停止服務的訊息" >&2; exit 1; }

# prerm 的 systemctl disable 與 postinst 的 systemctl enable 各印一行
# 「Removed …rustdesk.service」「Created symlink …」；照樣執行，用 --quiet 收掉訊息。
sed -i 's#^\([[:space:]]*\)systemctl disable rustdesk || true$#\1systemctl --quiet disable rustdesk || true#' "$root/DEBIAN/prerm"
grep -q 'systemctl --quiet disable rustdesk || true' "$root/DEBIAN/prerm" || { echo "官方 prerm 的內容和預期不同，未能把 systemctl disable 改成 --quiet" >&2; exit 1; }
sed -i 's#^\([[:space:]]*\)systemctl enable rustdesk$#\1systemctl --quiet enable rustdesk#' "$root/DEBIAN/postinst"
grep -q 'systemctl --quiet enable rustdesk$' "$root/DEBIAN/postinst" || { echo "官方 postinst 的內容和預期不同，未能把 systemctl enable 改成 --quiet" >&2; exit 1; }

# 安裝包只應含 usr/ 底下的程式與資源。
extra=$(cd "$root" && find . -mindepth 1 -maxdepth 1 ! -name usr ! -name DEBIAN)
[ -z "$extra" ] || { echo "官方安裝包含有 usr/ 以外的檔案：$extra" >&2; exit 1; }
[ -f "$root/usr/share/rustdesk/lib/librustdesk.so" ] || { echo "找不到 usr/share/rustdesk/lib/librustdesk.so" >&2; exit 1; }

install -m 0644 "$lib" "$root/usr/share/rustdesk/lib/librustdesk.so"

doc=$root/usr/share/doc/rustdesk
mkdir -p "$doc"
cat > "$doc/README.jetson" <<EOF
RustDesk $upstream for Jetson Nano ($version) - unofficial build
Source: https://github.com/yeeN1234/Rustdesk-4-JetsonNano

librustdesk.so is rebuilt for L4T R32.7 (Ubuntu 18.04, GLIBC 2.27) with Tegra
hardware encoding (nvv4l2vp8enc / nvv4l2h264enc / nvv4l2h265enc through GStreamer);
the user interface files are those of the official RustDesk $upstream arm64 package.

Runtime switches (environment of the rustdesk service):
  RUSTDESK_JETSON_VP8=0       VP8 uses libvpx instead of the hardware encoder
  RUSTDESK_JETSON_H26X=0      do not offer H.264 / H.265
  RUSTDESK_MOUSE_COALESCE=0   do not coalesce queued mouse moves
EOF
chmod 0644 "$doc/README.jetson"

# 18.04 沒有 gstreamer1.0-pipewire（只有 Wayland 擷取用得到），curl 程式本身沒有呼叫，
# 這兩個拿掉，離線也能安裝。其餘是 librustdesk.so 與 Flutter 介面實際連結到的函式庫。
cat > "$root/DEBIAN/control" <<EOF
Package: rustdesk
Section: net
Priority: optional
Version: $version
Architecture: arm64
Maintainer: yeeN1234 <92346271+yeeN1234@users.noreply.github.com>
Homepage: https://github.com/yeeN1234/Rustdesk-4-JetsonNano
Depends: libgtk-3-0t64 | libgtk-3-0, libxcb-randr0, libxdo3 | libxdo4, libxfixes3, libxcb-shape0, libxcb-xfixes0, libasound2t64 | libasound2, libsystemd0, libva2, libva-drm2, libva-x11-2, libpulse0, libxtst6, libxcursor1, libgstreamer1.0-0, libgstreamer-plugins-base1.0-0, gstreamer1.0-plugins-base
Recommends: nvidia-l4t-gstreamer, libayatana-appindicator3-1 | libappindicator3-1
Description: RustDesk $upstream remote desktop, Jetson Nano build (unofficial)
 Official RustDesk $upstream user interface with librustdesk.so rebuilt for
 L4T R32.7 (Ubuntu 18.04), using the Tegra hardware encoders for VP8, H.264
 and H.265, coalescing queued mouse moves and showing animated cursors.
 Without the L4T GStreamer encoders it falls back to software encoding.
EOF

(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$root/DEBIAN/md5sums"
chmod 0644 "$root/DEBIAN/control" "$root/DEBIAN/md5sums"
chmod 0755 "$root/DEBIAN"/preinst "$root/DEBIAN"/postinst "$root/DEBIAN"/prerm "$root/DEBIAN"/postrm

mkdir -p "$out"
deb=$out/rustdesk-$version-jetson-arm64.deb
dpkg-deb --root-owner-group -Zxz --build "$root" "$deb" >/dev/null
dpkg-deb -I "$deb" | sed -n '/Package:/,$p'
sha256sum "$deb"
