"""Whole runs of several builds of the program, in turn (docs/rust-sdk-native.md).

usage: python eval/sdkbench/programs.py DOCX... -- BINARY...
"""
import statistics
import subprocess
import sys
import time

at = sys.argv.index("--")
for path in sys.argv[1:at]:
    times = {b: [] for b in sys.argv[at + 1:]}
    begun = time.perf_counter()
    while time.perf_counter() - begun < 8:
        for binary in times:
            start = time.perf_counter()
            subprocess.run([binary, "docx", "read", path], stdout=subprocess.DEVNULL, check=True)
            times[binary].append(time.perf_counter() - start)
    for binary, t in times.items():
        print("%-10s %-50s %7.2f ms (n=%d)" % (path.rsplit("/", 1)[-1], binary[-50:], statistics.median(t) * 1e3, len(t)))
