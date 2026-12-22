"""Where the time of a Python SDK call goes (docs/rust-sdk-native.md).

usage: PYTHONPATH=packaging/python python eval/sdkbench/python_call.py BINARY SCRATCH DOCX...

Medians in ms. Each phase is a wrapper around a private function of the SDK.
"""
import statistics
import sys
import time

import documentdriver
from documentdriver import _document, _engine, _run, _transport, docx

spent = {}


def timed(owner, name, label):
    """Add the time of owner.name to spent[label]."""
    inner = getattr(owner, name)

    def outer(*args, **kwargs):
        start = time.perf_counter()
        try:
            return inner(*args, **kwargs)
        finally:
            spent[label] = spent.get(label, 0.0) + time.perf_counter() - start

    setattr(owner, name, outer)


timed(_run.subprocess, "Popen", "start")
timed(_run, "_wait", "wait")
timed(_run, "_read_capped", "read output")
timed(_transport, "_parse_object", "parse JSON")
timed(_run._PrivateDirectory, "__init__", "make dirs")
timed(_run, "_remove", "remove dirs")
timed(_engine.Snapshot, "fill", "copy and hash in")
timed(_engine.Snapshot, "adopt", "hash the output")

binary, scratch = sys.argv[1], sys.argv[2]
engine = documentdriver.Engine(binary=binary, scratch=scratch)
for path in sys.argv[3:]:
    data = open(path, "rb").read()
    plan = docx.Plan(change_mode="direct").document_set_properties(title="x")
    calls = {
        "open": lambda d: docx.open(data, engine=engine).close(),
        "read": lambda d: d.read(),
        "apply": lambda d: d.apply(plan).document.close(),
    }
    for name, call in calls.items():
        with docx.open(data, engine=engine) as document:
            call(document)
            rows, begun = [], time.perf_counter()
            while len(rows) < 7 or (len(rows) < 100 and time.perf_counter() - begun < 2.5):
                spent.clear()
                start = time.perf_counter()
                call(document)
                rows.append(dict(spent, total=time.perf_counter() - start))
        keys = sorted({k for r in rows for k in r} - {"total"})
        print("%-9s %-5s n=%-3d total %7.2f |" % (path.rsplit("/", 1)[-1], name, len(rows), statistics.median(r["total"] for r in rows) * 1e3),
              ", ".join("%s %.2f" % (k, statistics.median(r.get(k, 0) for r in rows) * 1e3) for k in keys))
