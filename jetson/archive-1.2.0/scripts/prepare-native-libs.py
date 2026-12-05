"""Extract Bionic development packages into a private native-build prefix."""
import argparse
import os
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser()
parser.add_argument("toolchain", type=Path)
parser.add_argument("packages", nargs="+")
args = parser.parse_args()
base = args.toolchain.resolve()
debs = base / "debs"
root = base / "sysroot"
pcdir = base / "pkgconfig"
for path in (debs, root, pcdir):
    path.mkdir(exist_ok=True)
subprocess.run(["apt-get", "download", *args.packages], cwd=str(debs), check=True)
for archive in sorted(debs.glob("*.deb")):
    subprocess.run(["dpkg-deb", "-x", str(archive), str(root)], check=True)

# Link development aliases to the matching SONAME already present on this host.
for link in root.rglob("*.so"):
    if link.is_symlink() and not link.exists():
        soname = Path(os.readlink(str(link))).name
        for libdir in ("/usr/lib/aarch64-linux-gnu", "/lib/aarch64-linux-gnu"):
            runtime = Path(libdir) / soname
            if runtime.is_file():
                link.unlink()
                link.symlink_to(runtime)
                break

for pc in root.rglob("*.pc"):
    lines = []
    for line in pc.read_text().splitlines():
        key, sep, val = line.partition("=")
        if sep and val.startswith("/usr") and key in ("prefix", "original_prefix", "libdir", "includedir"):
            line = key + "=" + str(root) + val
        lines.append(line)
    (pcdir / pc.name).write_text("\n".join(lines) + "\n")
