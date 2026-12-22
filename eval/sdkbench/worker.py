"""A process per call against a worker and a child started ahead (docs/rust-sdk-native.md).

usage: python eval/sdkbench/worker.py BINARY SDKWORKER DIR DOCX...    (Linux)

The document is a file in every form, and the result comes back by pipe, so
the forms differ only in the process. Medians in ms, memory in MB.
"""
import json
import statistics
import struct
import subprocess
import sys
import time

binary, sdkworker, work = sys.argv[1:4]


class Worker:
    """An sdkworker process."""

    def __init__(self, *flags):
        self.p = subprocess.Popen([sdkworker, *flags], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        time.sleep(0.005)  # past its start

    def call(self, args):
        words = [w.encode() for w in [work, *args]]
        self.p.stdin.write(struct.pack("<I", len(words)) + b"".join(struct.pack("<I", len(w)) + w for w in words))
        self.p.stdin.flush()
        code, n = struct.unpack("<II", self.p.stdout.read(8))
        out = self.p.stdout.read(n)
        self.p.stdout.read(struct.unpack("<I", self.p.stdout.read(4))[0])
        assert code == 0, args
        return out

    def rss(self):
        for line in open("/proc/%d/status" % self.p.pid):
            if line.startswith("VmRSS"):
                return int(line.split()[1]) / 1024

    def close(self):
        self.p.stdin.close()
        self.p.stdout.close()
        self.p.wait()


def many(call, seconds=2.0, most=300):
    """The median time of call in ms, and how often it ran."""
    times, begun = [], time.perf_counter()
    while len(times) < 5 or (len(times) < most and time.perf_counter() - begun < seconds):
        start = time.perf_counter()
        call()
        times.append(time.perf_counter() - start)
    return statistics.median(times) * 1e3, len(times)


plan = work + "/bench-plan.json"
if __name__ == "__main__":
    with open(plan, "w") as f:
        json.dump({"change_mode": "direct", "ops": [{"op": "document.set_properties", "title": "x"}]}, f)

for path in sys.argv[4:] if __name__ == "__main__" else ():
    for args in (["docx", "read", path], ["docx", "apply", path, plan, "-o", work + "/bench-out.docx"]):
        shown = "%s %s" % (args[1], path.rsplit("/", 1)[-1])
        want = subprocess.run([binary, *args], stdout=subprocess.PIPE, check=True).stdout
        ms, n = many(lambda: subprocess.run([binary, *args], stdout=subprocess.PIPE, check=True))
        print("%-16s %-24s %7.2f  (n=%d)" % (shown, "process per call", ms, n))

        times, begun = [], time.perf_counter()
        while len(times) < 5 or (len(times) < 150 and time.perf_counter() - begun < 2):
            ahead = Worker("--one")
            start = time.perf_counter()
            got = ahead.call(args)
            times.append(time.perf_counter() - start)
            ahead.close()
        assert got == want
        print("%-16s %-24s %7.2f  (n=%d)" % (shown, "child started ahead", statistics.median(times) * 1e3, len(times)))

        for flags in ((), ("--same-thread",)):
            worker = Worker(*flags)
            first = worker.rss()
            assert worker.call(args) == want
            one = worker.rss()
            ms, n = many(lambda: worker.call(args))
            last = worker.rss()
            print("%-16s %-24s %7.2f  (n=%d)  RSS %.1f idle, %.1f after 1, %.1f after %d: %.3f per call"
                  % (shown, "worker " + " ".join(flags), ms, n, first, one, last, n + 1, (last - one) / n))
            worker.close()
