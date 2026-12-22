"""The time to run a program and wait for it, and what a large host adds (docs/rust-sdk-native.md).

usage: python eval/sdkbench/start.py HOST_MB DOCX BINARY...
"""
import statistics
import subprocess
import sys
import time

ballast = b"\1" * (int(sys.argv[1]) << 20)
for binary in sys.argv[3:]:
    for words in (["--version"], ["docx", "read", sys.argv[2]]):
        start, whole = [], []
        for _ in range(200):
            t = time.perf_counter()
            p = subprocess.Popen([binary, *words], stdout=subprocess.DEVNULL, cwd="/")
            start.append(time.perf_counter() - t)
            p.wait()
            whole.append(time.perf_counter() - t)
        print("host %d MB, Python %d.%d, %-42s %-10s start %.2f, whole %.2f"
              % (len(ballast) >> 20, *sys.version_info[:2], binary[-42:], " ".join(words[:2]),
                 statistics.median(start) * 1e3, statistics.median(whole) * 1e3))
