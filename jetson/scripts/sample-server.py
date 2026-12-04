"""Emit one JSON record per tegrastats interval for the RustDesk server PID."""
import argparse
import json
import os
import re
import subprocess
import time
from pathlib import Path


def snapshot(proc):
    fields = (proc / "stat").read_text().rsplit(")", 1)[1].split()
    rss = re.search(r"^VmRSS:\s+(\d+)", (proc / "status").read_text(), re.M)
    ticks = list(map(int, Path("/proc/stat").read_text().splitlines()[0].split()[1:9]))
    return (time.monotonic(), int(fields[19]), int(fields[11]) + int(fields[12]),
            int(rss.group(1)), sum(ticks), ticks[3] + ticks[4])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("pid", type=int)
    parser.add_argument("samples", type=int)
    args = parser.parse_args()
    proc = Path("/proc") / str(args.pid)
    hz = os.sysconf("SC_CLK_TCK")
    previous = snapshot(proc)
    reader = subprocess.Popen(["tegrastats", "--interval", "1000"], stdout=subprocess.PIPE,
                              universal_newlines=True)
    try:
        for _ in range(args.samples):
            line = reader.stdout.readline().strip()
            if not line:
                raise RuntimeError("tegrastats stopped")
            current = snapshot(proc)
            if previous[1] != current[1]:
                raise RuntimeError("server PID was reused")
            dt = current[0] - previous[0]
            busy = 1 - (current[5] - previous[5]) / (current[4] - previous[4])
            print(json.dumps(dict(pid=args.pid, seconds=round(dt, 3),
                server_cpu_one_core_pct=round(100 * (current[2]-previous[2]) / hz / dt, 2),
                host_busy_pct=round(100 * busy, 2), server_rss_kib=current[3],
                tegrastats=line)), flush=True)
            previous = current
    finally:
        reader.terminate()
        reader.wait()


if __name__ == "__main__":
    main()
