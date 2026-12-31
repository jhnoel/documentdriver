# documentdriver

Read, edit and create docx, pptx, vsdx and xlsx documents from the command line
or from Python. One program with nothing to install beside it,
built for agents: each call prints one JSON result or one errors object,
an edit is a plan applied all or nothing, and everything it did not
target stays byte for byte. Wheels exist for macOS arm64 and linux
x86_64 and aarch64 (glibc and musl).

## Command line

```sh
uv tool install documentdriver   # or: pip install documentdriver
documentdriver docx find report.docx draft
documentdriver docx apply report.docx plan.json -o out.docx
uvx documentdriver read deck.pptx   # once, without installing
```

Installing puts the program on PATH; `python -m documentdriver` runs it
too. `documentdriver help` lists the formats and their commands,
and `documentdriver docx help ops` the operations a plan takes.

## Python

```python
from documentdriver import docx

doc = docx.open("report.docx")              # a path, bytes or a binary file object
plan = docx.Plan(change_mode="track", author="Ada", base=doc.base)
for m in doc.find("draft")["matches"]:
    plan.text_replace(at=m["id"], select="draft", with_="final", all=True)
res = doc.apply(plan)                       # all or nothing; doc itself never changes
res.document.save("report-edited.docx")
```

`docx`, `pptx`, `vsdx` and `xlsx` each have a `Document` with one method
per command and a `Plan` with one method per operation, both typed.
Results are the program's JSON. A refusal raises the class of its error
code from `documentdriver.errors` (`NotFoundError`, `StaleBaseError`),
an `EngineError` with `code`, `path`, `message` and `hint`.

The low-level call takes the arguments of the command line:

```python
import documentdriver

with open("report.docx", "rb") as f:
    files = {"report.docx": f.read()}

# Find a paragraph, then replace text in it as a tracked change.
found, _ = documentdriver.run("docx", ["find", "report.docx", "draft"], files)
plan = {"base": found["base"], "change_mode": "track", "author": "Agent", "ops": [
    {"op": "text.replace", "at": found["matches"][0]["id"],
     "select": "draft", "with": "final report"}]}
result, edited = documentdriver.run("docx", ["apply", "report.docx", "-", "-o", "out.docx"],
                                    files, stdin=plan, output="out.docx")
```

`run()` makes one call in a private directory and returns the parsed
result and the output file's bytes, or raises `EngineError` with the
contract's errors (`code`, `path`, `message`, `hint`).
`run(None, ["read", "in.bin"], ...)` takes the format from the document;
the result's `format` says which. `command("docx")` returns the argv
prefix of one format's commands, to run the program yourself, after
checking it against the SHA-256 recorded when the wheel was built.

Commands, plans, results and errors: [the agent contract](https://github.com/jhnoel/documentdriver/blob/main/docs/contract.md).
