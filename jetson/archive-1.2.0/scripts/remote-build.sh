#!/bin/bash
set -eu
# Build on one Jetson, deliver to another. Run from the repository root on the
# development machine (Linux, macOS or Git Bash on Windows).
#
#   remote-build.sh sync            send the working tree to the build machine
#   remote-build.sh build           start a detached build there and wait for it
#   remote-build.sh wait            wait for a build that is already running
#   remote-build.sh deliver LABEL   copy the binary to the test machine
#   remote-build.sh all LABEL       sync, build, deliver
#
# Settings come from the environment or from jetson/scripts/remote.env (not
# tracked by git):
#   BUILD_SSH   ssh destination of the build machine, e.g. user@host
#   BUILD_DIR   directory there holding src/ and toolchain/ (see BUILD.md)
#   TEST_SSH    ssh destination of the test machine
#   TEST_DIR    directory there holding switch-test.sh and the test binaries
#   SSH_OPTS    extra ssh options (optional)
#
# Only tracked and new non-ignored files are sent, with the line endings git
# stores, and only files whose content changed are rewritten on the build
# machine, so cargo rebuilds incrementally. Files deleted locally are not
# deleted there. Nothing is installed: `deliver` prints the switch command,
# which needs sudo on the test machine.

here=$(cd "$(dirname "$0")" && pwd)
[ -f "$here/remote.env" ] && . "$here/remote.env"
: "${BUILD_SSH:?set BUILD_SSH}" "${BUILD_DIR:?set BUILD_DIR}"
SSH_OPTS=${SSH_OPTS:-}
b() { ssh $SSH_OPTS -o BatchMode=yes -o ServerAliveInterval=30 "$BUILD_SSH" "$@"; }
t() { ssh $SSH_OPTS -o BatchMode=yes "$TEST_SSH" "$@"; }

sync() {
    if b "pgrep -x cargo >/dev/null"; then
        echo "a build is running on the build machine; not syncing" >&2
        exit 1
    fi
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' EXIT
    cp "$(git rev-parse --git-dir)/index" "$tmp"
    tree=$(GIT_INDEX_FILE=$tmp git add -A . && GIT_INDEX_FILE=$tmp git write-tree)
    echo "tree $tree (HEAD $(git rev-parse --short HEAD))"
    # core.eol=lf: without it git archive writes CRLF on Windows.
    git -c core.autocrlf=false -c core.eol=lf archive --format=tar "$tree" | gzip -1 | b "
        set -eu
        cd '$BUILD_DIR'
        rm -rf stage && mkdir stage
        tar xzf - -C stage
        rsync -rlc --itemize-changes --exclude=/target --exclude=/.git stage/ src/
        rm -rf stage
        echo '$tree' > src-tree"
}

wait_build() {
    b "
        set -eu
        cd '$BUILD_DIR'
        while pgrep -x cargo >/dev/null; do sleep 10; done
        [ -f build.exit ] || { echo 'no build.exit: the build was not started by this script'; exit 1; }
        echo \"exit=\$(cat build.exit) seconds=\$(( \$(stat -c %Y build.exit) - \$(cat build.start) ))\"
        tail -3 build.log
        [ \"\$(cat build.exit)\" = 0 ] || exit 1
        sha256sum src/target/release/rustdesk"
}

build() {
    b "
        set -eu
        cd '$BUILD_DIR/src'
        if pgrep -x cargo >/dev/null; then echo 'a build is already running' >&2; exit 1; fi
        rm -f ../build.exit
        date +%s > ../build.start
        setsid nohup bash -c 'bash jetson/scripts/build-release.sh ../toolchain > ../build.log 2>&1; echo \$? > ../build.exit' </dev/null >/dev/null 2>&1 &
        sleep 1"
    wait_build
}

deliver() {
    label=${1:?supply a label for the binary}
    : "${TEST_SSH:?set TEST_SSH}" "${TEST_DIR:?set TEST_DIR}"
    case $label in *[!A-Za-z0-9._-]*) echo "label: letters, digits, . _ - only" >&2; exit 1 ;; esac
    want=$(b "sha256sum '$BUILD_DIR/src/target/release/rustdesk'" | cut -d' ' -f1)
    dest="$TEST_DIR/rustdesk-$label"
    if t "[ -e '$dest' ]"; then
        echo "$dest already exists on the test machine; choose another label" >&2
        exit 1
    fi
    b "cat '$BUILD_DIR/src/target/release/rustdesk'" | t "cat > '$dest.part'"
    got=$(t "sha256sum '$dest.part'" | cut -d' ' -f1)
    if [ "$want" != "$got" ]; then
        t "rm -f '$dest.part'"
        echo "checksum mismatch after copy: $want != $got" >&2
        exit 1
    fi
    t "chmod 755 '$dest.part' && mv '$dest.part' '$dest'"
    echo "delivered $dest"
    echo "sha256 $want"
    echo "switch (on the test machine; run rollback-test.sh first if a test build is active):"
    echo "  sudo $TEST_DIR/switch-test.sh $dest $want"
}

case ${1:-} in
    sync) sync ;;
    build) build ;;
    wait) wait_build ;;
    deliver) deliver "${2:-}" ;;
    all) sync; build; deliver "${2:-}" ;;
    *) sed -n '3,12p' "$0" >&2; exit 2 ;;
esac
