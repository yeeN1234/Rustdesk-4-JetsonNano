#!/bin/bash
set -eu
# Run in the patched RustDesk checkout, passing the private toolchain directory.
t=$(realpath "${1:?supply the toolchain directory}")
export PATH="$t/prefix/bin:$PATH"
export CARGO_HOME="$t/cargo-home"
export VCPKG_ROOT="$t/thirdparty/vcpkg"
export LIBCLANG_PATH="$t/sysroot/usr/lib/llvm-10/lib"
export BINDGEN_EXTRA_CLANG_ARGS="-isystem $LIBCLANG_PATH/clang/10.0.0/include"
export PKG_CONFIG_PATH="$t/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
export LIBRARY_PATH="$t/sysroot/usr/lib/aarch64-linux-gnu${LIBRARY_PATH:+:$LIBRARY_PATH}"
export C_INCLUDE_PATH="$t/sysroot/usr/include:$t/sysroot/usr/include/aarch64-linux-gnu${C_INCLUDE_PATH:+:$C_INCLUDE_PATH}"
nice -n 10 cargo build --locked --offline --jobs 2 --bin rustdesk --features scrap/jetson-vp8
