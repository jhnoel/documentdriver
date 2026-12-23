"""Tables of the trials in a directory of trials.py: report.py OUT

Intervals are 95%: Wilson's for a pass rate; for means and ratios, 4000
resamples of whole tasks, as trials of one task are alike.
"""
import collections, glob, json, math, random, re, sys

MEASURES = [("cost, $", "usd", "%.4f"), ("input, k tokens", "inp", "%.1f"), ("output, k tokens", "out", "%.2f"), ("turns", "turns", "%.1f"),
            ("tool output, k chars", "toolchars", "%.1f"), ("failed calls", "failed", "%.2f"), ("time, s", "wall", "%.1f")]
SCALE = {"inp": 1000, "out": 1000, "toolchars": 1000}
# What went wrong in a call, by what it printed; the first that fits a line counts.
KINDS = [("wrong command line", r'"code": ?"usage"|UsageError|unexpected argument'), ("unknown help topic", r"no help for"),
         ("unknown operation", r"unknown operation"), ("invalid plan", r"\binvalid_plan\b|InvalidPlan"),
         ("invalid operation", r"\binvalid_operation\b|InvalidOperation"), ("not found", r'"code": ?"not_found"|NotFound(?!Error)'),
         ("other error of the program", r'"errors":\[\{"code"|\bEngine(Error|Failure|Timeout)\b'),
         ("no such name or argument", r"AttributeError|NameError|ReferenceError|ImportError|is not a function|does not provide an export|unexpected keyword|positional argument|missing \d+ required"),
         ("other exception", r"^(Uncaught )?[\w.]*(Error|Exception): "), ("shell", r"^(bash|sh|sed|grep|cat|ls|jq): ")]


# A line that is an error even where the call ended well, as before "| head".
ERROR = re.compile(r'^(\{("format": ?"\w+", ?)?"errors": ?\[|(Uncaught )?[\w.]*(Error|Exception|Failure|Timeout): )')
# Python's, when "| head" has read enough.
NOISE = "BrokenPipeError"


def kinds(call):
    """The kinds of error a call shows."""
    found = set()
    for line in call["out"].splitlines():
        if NOISE not in line and (call["exit"] or ERROR.search(line)):
            found.update([k for k, pattern in KINDS if re.search(pattern, line)][:1])
    other = "exit 1 alone (diff, grep)" if call["exit"] == 1 else "exit %d, no known message" % call["exit"]
    return found or ({other} if call["exit"] else set())


def wilson(k, n):
    """The interval of a rate of k in n."""
    z, p = 1.96, k / n
    mid, half = p + z * z / 2 / n, z * math.sqrt(p * (1 - p) / n + z * z / 4 / n / n)
    return (mid - half) / (1 + z * z / n), (mid + half) / (1 + z * z / n)


def resampled(tasks, value):
    """value of the tasks, and its interval when whole tasks are drawn again."""
    rng = random.Random(1)
    drawn = sorted(value([rng.choice(tasks) for _ in tasks]) for _ in range(4000))
    return value(tasks), drawn[100], drawn[3899]


def main():
    """Prints the tables."""
    trials = []
    for f in sorted(glob.glob(sys.argv[1] + "/*/result.json")):
        trials.append(json.load(open(f)))
        trials[-1]["log"] = f[:-len("result.json")] + "calls.jsonl"
    good = [t for t in trials if t["usd"] is not None and t["turns"] is not None]
    print("%d trials, $%.2f; %d without a result of the agent, left out below" % (len(trials), sum(t["usd"] or 0 for t in trials), len(trials) - len(good)))
    print("ends:", dict(collections.Counter((t["arm"], t["status"]) for t in trials if t["status"] != "ok")) or "all ok")
    arms = sorted({t["arm"] for t in good})
    by = collections.defaultdict(list)
    for t in good:
        by[t["arm"], t["task"]].append(t)

    def mean(arm, key):
        """The mean of key in the arm over tasks, each task weighing the same."""
        return lambda tasks: sum(sum(t[key] for t in by[arm, x]) / len(by[arm, x]) for x in tasks) / len(tasks) / SCALE.get(key, 1)

    print("\n| arm | trials | passed |" + "".join(" %s |" % m[0] for m in MEASURES) + "\n|" + " --- |" * (3 + len(MEASURES)))
    for a in arms:
        own = [t for t in good if t["arm"] == a]
        k, tasks = sum(t["passed"] is True for t in own), sorted({t["task"] for t in own})
        cells = ["%d (%.0f%% [%.0f, %.0f])" % ((k, 100 * k / len(own)) + tuple(100 * x for x in wilson(k, len(own))))]
        for _, key, form in MEASURES:
            cells.append(form % resampled(tasks, mean(a, key))[0] + " [%s, %s]" % tuple(form % x for x in resampled(tasks, mean(a, key))[1:]))
        print("| %s | %d | %s |" % (a, len(own), " | ".join(cells)))

    print("\nratios, over the tasks both arms have\n\n| | tasks |" + "".join(" %s |" % m[0] for m in MEASURES) + "\n|" + " --- |" * (2 + len(MEASURES)))
    pairs = [(a.replace("-before", "-after"), a) for a in arms if a.endswith("-before")] + [(a, "cli-" + w) for w in ("before", "after") for a in ("py-" + w, "js-" + w)]
    for a, b in pairs:
        tasks = sorted({t for x, t in by if x == a} & {t for x, t in by if x == b})
        if tasks:
            cells = []
            for _, key, _ in MEASURES:
                x, y = mean(a, key), mean(b, key)
                cells.append("%.2f [%.2f, %.2f]" % resampled(tasks, lambda drawn: x(drawn) / y(drawn) if y(drawn) else math.inf))
            print("| %s / %s | %d | %s |" % (a, b, len(tasks), " | ".join(cells)))

    shown = {a: collections.Counter() for a in arms}
    for t in good:
        try:
            calls = [json.loads(line) for line in open(t["log"])]
        except FileNotFoundError:
            calls = []  # it never used the shell
        shown[t["arm"]].update({k for c in calls for k in kinds(c)})
    print("\ntrials in which a call showed an error, by its kind\n\n| kind |" + "".join(" %s |" % a for a in arms) + "\n|" + " --- |" * (1 + len(arms)))
    for k in sorted({k for c in shown.values() for k in c}, key=lambda k: -sum(c[k] for c in shown.values())):
        print("| %s |%s" % (k, "".join(" %d |" % shown[a][k] for a in arms)))

    print("\nnot passed")
    for t in good:
        if t["passed"] is not True:
            print("- %s %s %d (%s): %s" % (t["task"], t["arm"], t["n"], t["status"], json.dumps(t["faults"])[:400]))


main()
