# Live agent requests

Twenty-six requests, worded as a person would ask them, that a headless
agent carries out with nothing but the program: its help, its error
messages and one input document. They exist to find what agents get wrong
(a refused form, a misleading help text, a result that does not show what
changed), not to score a model: there is no grader, and a run is read by a
person from the log and the output files.

- `requests/<id>.txt`: the first line names the input (`input: b/contract.docx`
  or `input: none`), the rest is the request. `d`, `e`, `q2` are Word, `x`
  and `y` Excel, `p` and `q1` PowerPoint, `v` and `w` Visio. Between them
  they call for every command and nearly every operation of the four
  formats; `create` in each.
- `inputs/a`, `inputs/b`: the input documents, written by the program's own
  `create` and `apply` from the HTML and plans beside them (provenance; the
  ids in a plan are those of the build that made the document).
- `prompt.txt`: what the agent is told around the request.
- `run.sh <program> <work dir> <id> [model]`: one request. The agent runs
  in a private mount namespace in which the repository, the temporary
  directory and this machine's agent transcripts are empty, so it cannot
  read the requests, the source or another run. It needs root and the
  `claude` command, and the work directory must be outside the repository.
- `wrap.sh`: stands in for the program in the agent's folder and records
  every call (arguments, plan and HTML files, streams, exit code).
- `summary.sh <work dir>`: calls, refused calls, turns and cost per
  request, and each refused call with its error.

```sh
cargo build --release --locked -p documentdriver
for r in eval/live/requests/*.txt; do
  eval/live/run.sh target/release/documentdriver /srv/dd-live "$(basename "$r" .txt)"
done
eval/live/summary.sh /srv/dd-live
```

The agent has a shell here, unlike the graded trials of this directory,
which give a model only the tool surface: do not compare numbers across
the two. A request is never reworded to suit a model's answer; a request
that is itself wrong is fixed and the reason recorded here.

Not checked by any of this: that an Office application opens an output.
