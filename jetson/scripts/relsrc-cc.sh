#!/bin/sh
# C/C++ compiler wrapper for release builds: a source file under the current directory is
# passed by its relative path, so __FILE__ (C assert messages) does not carry the build
# machine's directories. gcc 7 on Ubuntu 18.04 has no -fmacro-prefix-map.
# Install as tools/cc and tools/c++; it runs /usr/bin/cc or /usr/bin/c++ to match.
real=/usr/bin/${0##*/}
here=$(pwd -P)
for a do
    shift
    case $a in
        "$here"/*.c | "$here"/*.cc | "$here"/*.cpp | "$here"/*.S) a=${a#"$here"/} ;;
        "$PWD"/*.c | "$PWD"/*.cc | "$PWD"/*.cpp | "$PWD"/*.S) a=${a#"$PWD"/} ;;
    esac
    set -- "$@" "$a"
done
exec "$real" "$@"
