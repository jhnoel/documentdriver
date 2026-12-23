"""Agent trials of the command line against the SDKs. See README.md.

trials.py OUT -bench AGENTBENCH -program PROGRAM -surfaces DIR -arms A,B -model M [-effort E] -reps N [-tasks T,U] [-limit USD] [-first N] [-parallel N] [-start]
"""
import argparse, json, os, random, shutil, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
WHAT = {
    "cli": "The command line program `documentdriver`, which reads and edits Word, Excel, PowerPoint and Visio files, is installed. Use it for this.",
    "py": "The Python package `documentdriver`, which reads and edits Word, Excel, PowerPoint and Visio files, is installed for `python3`. Use it for this.",
    "js": "The npm package `documentdriver`, which reads and edits Word, Excel, PowerPoint and Visio files, is installed for `node` (ES modules, in /node_modules). Use it for this.",
}


def lines(path):
    """The JSON lines of a file; others, such as a warning, are left out."""
    if os.path.exists(path):
        for line in open(path):
            try:
                yield json.loads(line)
            except ValueError:
                pass


def one(o, task, arm, n):
    """Runs one trial, unless it has a result, and returns the result."""
    d = os.path.join(o.out, "%s.%s.%s.%d" % (task, arm, o.model, n))
    work, done = d + "/work", d + "/result.json"
    if os.path.exists(done):
        return json.load(open(done))
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(work)
    os.mkdir(d + "/tmp")
    given = os.path.join(o.out, "fixtures", task)
    prompt = open(given + "/prompt.txt").read()
    for f in os.listdir(given):
        if f != "prompt.txt":
            os.chmod(shutil.copy(os.path.join(given, f), work), 0o666)
    for p in (work, d + "/tmp"):
        os.chmod(p, 0o777)
    server = {"command": sys.executable, "args": [HERE + "/serve.py", HERE + "/box.sh", o.surfaces, arm, work, d + "/calls.jsonl"]}
    command = ["claude", "-p", "--model", o.model, *(["--effort", o.effort] if o.effort else []), "--tools", "", "--strict-mcp-config", "--mcp-config", json.dumps({"mcpServers": {"box": server}}),
               "--allowedTools", "mcp__box__shell", "--permission-mode", "dontAsk", "--setting-sources", "", "--disable-slash-commands",
               "--no-session-persistence", "--max-budget-usd", "0.80", "--output-format", "stream-json", "--verbose"]
    env = {k: v for k, v in os.environ.items() if k != "CLAUDE_EFFORT"}
    start, status = time.time(), None
    # An empty directory that says nothing of the trial.
    with tempfile.TemporaryDirectory(prefix="agent") as cwd, open(d + "/transcript.jsonl", "w") as log:
        try:
            subprocess.run(command, input=(prompt + "\n" + WHAT[arm.split("-")[0]]).encode(), stdout=log, stderr=subprocess.STDOUT, cwd=cwd, env=env, timeout=420)
        except subprocess.TimeoutExpired:
            status = "timeout"
    wall = time.time() - start
    r = next((x for x in lines(d + "/transcript.jsonl") if x.get("type") == "result"), {})
    graded = subprocess.run([o.bench, "-program", o.program, "grade", task, work], capture_output=True, text=True)
    try:
        g = json.loads(graded.stdout)
    except ValueError:
        g = {"pass": None, "faults": [graded.stderr]}
    u, calls = r.get("usage", {}), list(lines(d + "/calls.jsonl"))
    result = dict(
        task=task, arm=arm, model=o.model, effort=o.effort, n=n, status=status or ("ok" if r.get("subtype") == "success" else r.get("subtype", "none")),
        passed=g["pass"], faults=g["faults"], turns=r.get("num_turns"), calls=len(calls), failed=sum(c["exit"] != 0 for c in calls),
        inp=sum(u.get(k, 0) for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens")), out=u.get("output_tokens"),
        toolchars=sum(c["chars"] for c in calls), usd=r.get("total_cost_usd"), wall=round(wall, 1), toolsecs=round(sum(c["secs"] for c in calls), 1))
    with open(done, "w") as f:
        json.dump(result, f)
    return result


def spent(out):
    """What the trials with a result in out have cost, in dollars."""
    return sum(r["usd"] or 0 for d in os.listdir(out) for r in lines(os.path.join(out, d, "result.json")))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out")
    for name in ("bench", "program", "surfaces", "arms", "model", "tasks"):
        p.add_argument("-" + name, required=name != "tasks")
    p.add_argument("-reps", type=int, required=True)
    p.add_argument("-effort", help="the model's effort level; its default when left out")
    p.add_argument("-parallel", type=int, default=3)
    p.add_argument("-limit", type=float, help="start no trial once the trials here have cost this many dollars")
    p.add_argument("-first", type=int, help="only the first so many of the shuffled trials")
    p.add_argument("-start", action="store_true", help="start the agents; without it only their number is printed")
    o = p.parse_args()
    for k in ("out", "bench", "program", "surfaces"):
        setattr(o, k, os.path.abspath(getattr(o, k)))
    listed = subprocess.run([o.bench, "-program", o.program, "list"], capture_output=True, text=True, check=True).stdout
    tasks = [line.split("\t")[0] for line in listed.splitlines()]
    if o.tasks:
        held = [line.split("\t")[0] for line in listed.splitlines() if line.split("\t")[2] == "true"]
        named = [t for word in o.tasks.split(",") for t in (held if word == "held-out" else [word])]
        unknown = set(named) - set(tasks)
        if unknown:
            sys.exit("no task %s" % ", ".join(sorted(unknown)))
        tasks = list(dict.fromkeys(named))
    for arm in o.arms.split(","):
        if not os.path.isdir(os.path.join(o.surfaces, arm)) or arm.split("-")[0] not in WHAT:
            sys.exit("no surface %s" % arm)
    jobs = [(o, t, a, n) for n in range(1, o.reps + 1) for t in tasks for a in o.arms.split(",")]
    random.Random(1).shuffle(jobs)  # so that a slow quarter of an hour hits every arm
    jobs = jobs[:o.first]
    print(len(jobs), "trials with", o.model)
    if not o.start:
        return
    if not os.path.exists(o.out + "/fixtures"):
        subprocess.run([o.bench, "-program", o.program, "fixtures", o.out + "/fixtures"], check=True)
    with ThreadPoolExecutor(o.parallel) as pool:
        for r in pool.map(lambda j: None if o.limit is not None and spent(o.out) >= o.limit else one(*j), jobs):
            print(json.dumps(r) if r else "not started: the limit is reached", flush=True)


main()
