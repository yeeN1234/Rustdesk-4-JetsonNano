#!/usr/bin/env python3
"""每收到一行就回一行 time.time()，供 Windows 端量時鐘偏移。"""
import sys
import time

for _ in sys.stdin:
    sys.stdout.write("%.6f\n" % time.time())
    sys.stdout.flush()
