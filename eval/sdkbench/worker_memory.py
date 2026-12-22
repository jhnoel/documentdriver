"""How a worker's memory and speed go over many calls (docs/rust-sdk-native.md).

usage: python eval/sdkbench/worker_memory.py SDKWORKER DIR CALLS DOCX...    (Linux)
"""
import statistics
import sys
import time

sys.argv[1:1] = ["-"]  # worker.py's first argument, not used here
from worker import Worker  # noqa: E402

calls = int(sys.argv[4])
for path in sys.argv[5:]:
    for flags in ((), ("--same-thread",)):
        worker, times, shown = Worker(*flags), [], []
        for i in range(calls):
            start = time.perf_counter()
            worker.call(["docx", "read", path])
            times.append((time.perf_counter() - start) * 1e3)
            if (i + 1) % (calls // 5) == 0:
                shown.append("%d: %.0f MB %.2f ms" % (i + 1, worker.rss(), statistics.median(times[-calls // 5:])))
        print(path.rsplit("/", 1)[-1], *flags, "|", ", ".join(shown))
        worker.close()
