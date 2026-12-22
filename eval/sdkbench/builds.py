"""Builds of the program against each other: time, processor time, page faults and memory.

usage: python eval/sdkbench/builds.py SECONDS DOCX... -- NAME=BINARY...    (Unix; docs/rust-sdk-native.md)

Medians of `docx read`, the builds in turn; ms, faults, and MB.
"""
import os
import statistics
import subprocess
import sys
import time

at = sys.argv.index("--")
builds = [b.split("=", 1) for b in sys.argv[at + 1:]]
for path in sys.argv[2:at]:
    runs = {name: [] for name, _ in builds}
    begun = time.perf_counter()
    while time.perf_counter() - begun < float(sys.argv[1]):
        for name, binary in builds:
            t = time.perf_counter()
            p = subprocess.Popen([binary, "docx", "read", path], stdout=subprocess.DEVNULL)
            _, status, use = os.wait4(p.pid, 0)
            runs[name].append((1e3 * (time.perf_counter() - t), 1e3 * use.ru_utime, 1e3 * use.ru_stime, use.ru_minflt, use.ru_maxrss / 1024))
            if status:
                sys.exit(f"{binary}: status {status}")
    for name, rows in runs.items():
        whole, user, system, faults, peak = map(statistics.median, zip(*rows))
        print(f"{os.path.basename(path):10} {name:12} whole {whole:6.1f}  user {user:6.1f}  system {system:5.1f}  faults {faults:7.0f}  peak {peak:5.1f}  (n={len(rows)})")
