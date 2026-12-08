#!/bin/sh
# C/C++ compiler wrapper for release builds, so the library does not carry the build
# machine's directories:
# - a source file under the current directory is passed by its relative path, so __FILE__
#   (C assert messages) is relative. gcc 7 on Ubuntu 18.04 has no -fmacro-prefix-map.
# - the vendored OpenSSL is told its engines and modules live under /usr/local/lib (what a
#   stock OpenSSL build uses) instead of its throw-away install directory under target/.
# Install as tools/cc and tools/c++, put tools/ first on PATH and set CC=cc CXX=c++ (OpenSSL
# records the compiler command as given); it runs /usr/bin/cc or /usr/bin/c++ to match.
real=/usr/bin/${0##*/}
here=$(pwd -P)
for a do
    shift
    case $a in
        "$here"/*.c | "$here"/*.cc | "$here"/*.cpp | "$here"/*.S) a=${a#"$here"/} ;;
        "$PWD"/*.c | "$PWD"/*.cc | "$PWD"/*.cpp | "$PWD"/*.S) a=${a#"$PWD"/} ;;
        -DENGINESDIR=\"/*\" | -DMODULESDIR=\"/*\")
            d=${a%\"}
            a="${a%%=*}=\"/usr/local/lib/${d##*/}\"" ;;
    esac
    set -- "$@" "$a"
done
exec "$real" "$@"
