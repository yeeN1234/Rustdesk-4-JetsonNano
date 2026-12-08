# x86_64 container that cross-compiles librustdesk.so for Jetson Nano (Ubuntu 18.04 arm64, gcc 7, glibc 2.27).
FROM ubuntu:18.04
ENV DEBIAN_FRONTEND=noninteractive
RUN dpkg --add-architecture arm64 \
 && sed -i 's/^deb /deb [arch=amd64] /' /etc/apt/sources.list \
 && for s in bionic bionic-updates bionic-security; do \
      echo "deb [arch=arm64] http://ports.ubuntu.com/ubuntu-ports $s main universe"; \
    done > /etc/apt/sources.list.d/arm64.list \
 && apt-get update \
 && apt-get install -y --no-install-recommends \
      ca-certificates curl git make perl pkg-config python3 cmake nasm xz-utils file binutils \
      build-essential crossbuild-essential-arm64 clang-10 libclang-10-dev \
 && rm -rf /var/lib/apt/lists/*
# arm64 development libraries. Their maintainer scripts cannot run here (arm64 binaries), and
# only the files are needed, so a script that fails is replaced by a no-op and dpkg resumes.
COPY arm64-dev.txt /tmp/arm64-dev.txt
RUN apt-get update \
 && (apt-get install -y --no-install-recommends $(sed 's/$/:arm64/' /tmp/arm64-dev.txt) || true) \
 && n=0; while ! dpkg --configure -a >/tmp/cfg.log 2>&1; do \
      n=$((n+1)); [ $n -lt 80 ] || { cat /tmp/cfg.log; exit 1; }; \
      p=$(sed -n 's/^dpkg: error processing package \([^ ]*\) .*/\1/p' /tmp/cfg.log | head -1); \
      [ -n "$p" ] || { cat /tmp/cfg.log; exit 1; }; \
      echo "no-op maintainer script: $p" | tee -a /noop-postinst.txt; \
      printf '#!/bin/sh\nexit 0\n' > /var/lib/dpkg/info/$p.postinst; \
    done; \
    apt-get install -y --no-install-recommends $(sed 's/$/:arm64/' /tmp/arm64-dev.txt) \
 && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo-tools PATH=/opt/cargo-tools/bin:$PATH
RUN curl -sSf https://sh.rustup.rs -o /tmp/rustup.sh \
 && sh /tmp/rustup.sh -y --profile minimal --default-toolchain 1.75.0 --target aarch64-unknown-linux-gnu \
 && rm /tmp/rustup.sh && chmod -R a+rX /opt/rustup /opt/cargo-tools
# Host-side OpenSSL: a build-time dependency (runs on x86_64) links the system library; it does not end up in the arm64 output.
RUN apt-get update && apt-get install -y --no-install-recommends libssl-dev && rm -rf /var/lib/apt/lists/*
