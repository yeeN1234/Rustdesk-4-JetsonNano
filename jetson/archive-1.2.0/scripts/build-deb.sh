#!/bin/bash
# Build the installable .deb: RustDesk 1.2.0 with the Flutter UI and this fork's
# changes, natively on a Jetson Nano, the way the official 1.2.0 linux-arm CI
# job does it (same flutter-elinux commit = Flutter 3.10.1, flutter_rust_bridge
# 1.75.3, build.py).
#
# Usage, in the root of this repository's checkout:
#   bash jetson/scripts/build-deb.sh <toolchain-dir> [work-dir]
#
# <toolchain-dir> is the private toolchain from jetson/docs/BUILD.md (Rust
# 1.72.1, vcpkg libraries, libclang 10 sysroot), the same one build-release.sh
# takes. [work-dir] (default ~/rustdesk-flutter-work) holds flutter-elinux,
# the pub cache and the finished package:
#   <work-dir>/rustdesk-jetson-nano_1.2.0+jetson<VERSION>_arm64.deb (+ .sha256)
#
# System packages needed once (the official CI installs the same list):
#   sudo apt-get install -y ninja-build clang libgtk-3-dev liblzma-dev \
#     libappindicator3-dev nasm yasm libpam0g-dev libxdo-dev libpulse-dev \
#     libva-dev libvdpau-dev libxcb-shape0-dev libxcb-xfixes0-dev \
#     libdbus-1-dev libglib2.0-dev fakeroot
#
# First run on a Nano 4 GB: about 1.5 hours (Rust ~50 min, Flutter ~15 min,
# downloads). The Rust part is incremental afterwards.
set -euo pipefail

t=$(realpath "${1:?supply the toolchain directory}")
w=$(realpath -m "${2:-$HOME/rustdesk-flutter-work}")
repo=$(pwd)
[ -f "$repo/build.py" ] && [ -d "$repo/flutter" ] || { echo "run in the root of the repository"; exit 1; }
mkdir -p "$w"

FLUTTER_ELINUX_COMMIT=410b3ca42f2cd0c485edf517a1666652bab442d4   # pinned by the official 1.2.0 CI; Flutter 3.10.1
FLUTTER_VERSION=3.10.5   # only for the x64 SDK the shader_lib is taken from, as in the CI
RUST_VERSION=1.72.1
JV=$(tr -d ' \n' < "$repo/VERSION")
DEB_VERSION="1.2.0+jetson$JV"
OUT="$w/rustdesk-jetson-nano_${DEB_VERSION}_arm64.deb"

step() { echo; echo "=== $* ($(date +%H:%M:%S))"; }

step "check system packages"
need="ninja-build clang libgtk-3-dev liblzma-dev libappindicator3-dev nasm yasm libpam0g-dev libxdo-dev libpulse-dev libva-dev libvdpau-dev libxcb-shape0-dev libxcb-xfixes0-dev libdbus-1-dev libglib2.0-dev fakeroot"
missing=""
for p in $need; do
    dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q "ok installed" || missing="$missing $p"
done
if [ -n "$missing" ]; then
    echo "missing:$missing"
    echo "install with: sudo apt-get install -y$missing"
    exit 1
fi

step "rustfmt (flutter_rust_bridge formats the generated Rust code with it)"
if [ ! -x "$t/prefix/bin/rustfmt" ]; then
    f=rustfmt-$RUST_VERSION-aarch64-unknown-linux-gnu
    ( cd "$t"
      curl -fsSLO "https://static.rust-lang.org/dist/$f.tar.xz"
      curl -fsSL "https://static.rust-lang.org/dist/$f.tar.xz.sha256" -o "$f.tar.xz.sha256"
      sha256sum -c "$f.tar.xz.sha256"
      tar -xf "$f.tar.xz"
      "./$f/install.sh" --prefix="$t/prefix" --disable-ldconfig )
fi

step "flutter-elinux $FLUTTER_VERSION"
F="$w/flutter-elinux"
[ -d "$F/.git" ] || git clone https://github.com/sony/flutter-elinux.git "$F"
git -C "$F" fetch -q || true
git -C "$F" reset -q --hard "$FLUTTER_ELINUX_COMMIT"

export PATH="$t/prefix/bin:$F/bin:$F/flutter/bin:$F/flutter/bin/cache/dart-sdk/bin:$PATH"
export CARGO_HOME="$t/cargo-home"
export VCPKG_ROOT="$t/thirdparty/vcpkg"
export LIBCLANG_PATH="$t/sysroot/usr/lib/llvm-10/lib"
export BINDGEN_EXTRA_CLANG_ARGS="-isystem $LIBCLANG_PATH/clang/10.0.0/include"
export PKG_CONFIG_PATH="$t/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
export LIBRARY_PATH="$t/sysroot/usr/lib/aarch64-linux-gnu${LIBRARY_PATH:+:$LIBRARY_PATH}"
export C_INCLUDE_PATH="$t/sysroot/usr/include:$t/sysroot/usr/include/aarch64-linux-gnu${C_INCLUDE_PATH:+:$C_INCLUDE_PATH}"
export CARGO_PROFILE_RELEASE_LTO=false            # same reason as build-release.sh
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
export PUB_CACHE="$w/pub-cache"

flutter-elinux precache --linux
# the arm64 engine lacks shader_lib; the official CI copies it from the x64 SDK
sl="$F/flutter/bin/cache/artifacts/engine/linux-arm64/shader_lib"
if [ ! -d "$sl" ]; then
    tmp=$(mktemp -d)
    curl -fsSL "https://storage.googleapis.com/flutter_infra_release/releases/stable/linux/flutter_linux_${FLUTTER_VERSION}-stable.tar.xz" \
        | tar -xJ -C "$tmp" flutter/bin/cache/artifacts/engine/linux-x64/shader_lib
    cp -R "$tmp/flutter/bin/cache/artifacts/engine/linux-x64/shader_lib" "$sl"
    rm -rf "$tmp"
fi

step "libclang for ffigen"
# ffigen looks for <LLVM_HOME>/lib/libclang.so; the toolchain only has libclang-10.so.1
mkdir -p "$w/llvm/lib"
ln -sfn "$t/sysroot/usr/lib/aarch64-linux-gnu/libclang-10.so.1" "$w/llvm/lib/libclang.so"
export LLVM_HOME="$w/llvm"

step "flutter pub get"
( cd "$repo/flutter" && flutter pub get )

step "Rust library with the Flutter bridge"
# Regenerate the bridge on every build: build.rs only reruns when
# src/flutter_ffi.rs changes, so drop the old output and touch the input.
rm -f src/bridge_generated.rs src/bridge_generated.io.rs \
      flutter/lib/generated_bridge.dart flutter/lib/generated_bridge.freezed.dart
touch src/flutter_ffi.rs
# libclang 10 from the sysroot cannot find its own headers (stdbool.h); without
# them ffigen emits "typedef bool = ..." and the Dart build fails. Add them for
# this step only. Do not apply build.py's Bool -> Uint8 sed afterwards either:
# flutter_rust_bridge 1.75.3 expects Bool, and the official CI skips it too.
C_INCLUDE_PATH="$C_INCLUDE_PATH:$LIBCLANG_PATH/clang/10.0.0/include" RUN_FFIGEN=1 \
    nice -n 5 cargo build --release --locked --jobs "${JOBS:-4}" --lib --features flutter,scrap/jetson-vp8
if grep -q "^typedef bool" flutter/lib/generated_bridge.dart; then
    echo "generated_bridge.dart maps bool wrongly; libclang did not find stdbool.h"; exit 1
fi
grep -qa nvv4l2h264enc target/release/liblibrustdesk.so || { echo "Jetson encoder missing from the library"; exit 1; }

step "Flutter UI and package (build.py)"
# build.py as in the official CI: flutter-elinux instead of flutter, arm64 bundle path
b="$repo/build-jetson-tmp.py"
trap 'rm -f "$b"' EXIT
sed -e "s/flutter build linux --release/flutter-elinux build linux/g" \
    -e "s/x64\/release/arm64\/release/g" "$repo/build.py" > "$b"
rm -f "$repo/rustdesk-1.2.0.deb"
nice -n 5 python3 "$b" --flutter --skip-cargo
mv "$repo/rustdesk-1.2.0.deb" "$w/rustdesk-1.2.0-buildpy.deb"

step "relabel as $DEB_VERSION"
p="$w/pkg"
rm -rf "$p"
dpkg-deb -R "$w/rustdesk-1.2.0-buildpy.deb" "$p"
mkdir -p "$p/usr/share/doc/rustdesk"
cp "$repo/LICENCE" "$p/usr/share/doc/rustdesk/copyright"
cat > "$p/usr/share/doc/rustdesk/README.Jetson" <<'TXT'
Unofficial RustDesk 1.2.0 build for NVIDIA Jetson Nano (JetPack 4.6),
with Tegra hardware VP8 / H.264 / H.265 encoding and pointer-move coalescing.
Not affiliated with or supported by RustDesk. AGPL-3.0, same as upstream.
Source: https://github.com/yeeN1234/Rustdesk-4-JetsonNano
TXT
c="$p/DEBIAN/control"
sed -i "s/^Version: .*/Version: $DEB_VERSION/" "$c"
# build.py reads the build host's arch wrongly and writes amd64
sed -i "s/^Architecture: .*/Architecture: arm64/" "$c"
sed -i "s|^Maintainer: .*|Maintainer: yeeN1234 <92346271+yeeN1234@users.noreply.github.com>|" "$c"
sed -i "s|^Homepage: .*|Homepage: https://github.com/yeeN1234/Rustdesk-4-JetsonNano|" "$c"
# libpulse0 is linked but missing from upstream's list; the other two are spelled out
sed -i "s|^Depends: \(.*\)|Depends: \1, libxtst6, libpulse0, libgstreamer1.0-0\nRecommends: nvidia-l4t-gstreamer|" "$c"
sed -i "s|^Description: .*|Description: RustDesk 1.2.0 for Jetson Nano with hardware encoding (unofficial build)\n Unofficial RustDesk 1.2.0 build for NVIDIA Jetson Nano (JetPack 4.6) using the\n Tegra hardware encoder (VP8, H.264, H.265) and coalescing queued pointer moves.\n Not affiliated with or supported by RustDesk.|" "$c"
sed -i '/^$/d' "$c"
# fakeroot: files owned by root in the package, not by the build user
fakeroot dpkg-deb -b "$p" "$OUT"
rm -rf "$p"
( cd "$w" && sha256sum "$(basename "$OUT")" > "$(basename "$OUT").sha256" )

step "done"
dpkg-deb -f "$OUT" Package Version Architecture
cat "$OUT.sha256"
