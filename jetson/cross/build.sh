#!/bin/sh
# Cross-compile librustdesk.so for Jetson Nano inside the rustdesk-cross:bionic container.
# Usage: ./build.sh [features] [jobs]     (run from ~/rustdesk-cross)
set -e
cd "$(dirname "$0")"
features=${1:-flutter,unix-file-copy-paste,jetson}
jobs=${2:-10}
exec nice -n 10 docker run --rm --name rustdesk-cross-build \
  --cpus "$jobs" --cpu-shares 256 --memory 9g \
  -u "$(id -u):$(id -g)" -e HOME=/tmp \
  -v "$PWD/src:/rustdesk" -v "$PWD/cargo:/cargo" \
  -v "$PWD/tools:/tools:ro" -v "$PWD/thirdparty/vcpkg:/vcpkg:ro" \
  -w /rustdesk \
  -e CARGO_HOME=/cargo -e VCPKG_ROOT=/vcpkg \
  -e PATH=/tools:/opt/cargo-tools/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
  -e CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
  -e CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++ \
  -e AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar \
  -e CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
  -e PKG_CONFIG_ALLOW_CROSS=1 \
  -e PKG_CONFIG_LIBDIR_aarch64_unknown_linux_gnu=/usr/lib/aarch64-linux-gnu/pkgconfig:/usr/share/pkgconfig \
  -e LIBCLANG_PATH=/usr/lib/llvm-10/lib \
  -e "BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu=-I/usr/aarch64-linux-gnu/include -I/usr/include/aarch64-linux-gnu" \
  -e CARGO_PROFILE_RELEASE_LTO=false -e CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  rustdesk-cross:bionic \
  cargo build --release --locked --jobs "$jobs" --lib --target aarch64-unknown-linux-gnu --features "$features"
