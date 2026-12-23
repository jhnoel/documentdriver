"""The SDK's surface against the program's own tables (documentdriver._spec).

Every command, flag, operation and error code has its method, parameter
or class, and the public names speak of documents, not processes.
"""

import importlib
import inspect
import json
import keyword
import os
import re
import tempfile
import unittest

import documentdriver
from documentdriver import _document, _engine, _formats, _help, _plan, _results, _spec, errors

from .helpers import DECK, ROOT

# Flags with no parameter: the method's shape supplies them, or they change only how the result is printed.
IMPLIED_FLAGS = {"out", "dry-run", "pretty", "help"}

# Words of the process underneath, which only the low-level API (run, EngineError.exit_code) may use.
PROCESS_WORDS = ("argv", "stdin", "stdout", "subprocess", "exit")
# What only a command line takes: a flag, -o, a spelled-out command, standard input.
COMMAND_LINE = r"(?<![\w-])(?<!var\()--[a-z]|\s-o\b|\bdocumentdriver \w|\bstdin\b"
LOW_LEVEL = {"run", "Run", "binary", "command", "names", "EngineError", "DEFAULT_TIMEOUT", "STDOUT_CAP", "STDERR_CAP"}


def ident(name):
    """Return the Python name of a wire name (docs/python-sdk-design.md, section 2)."""
    name = name.replace(".", "_").replace("-", "_")
    return name + "_" if keyword.iskeyword(name) else name


def module(name):
    """Return a format's module."""
    return importlib.import_module("documentdriver." + name)


def required(call):
    """Return a placeholder for each keyword-only parameter of call that has no default."""
    return {p.name: "x" for p in inspect.signature(call).parameters.values()
            if p.kind is p.KEYWORD_ONLY and p.default is p.empty}


def methods_of(command, flags):
    """Return the method names a command has: itself, its dry run, and one per other output form."""
    names = [ident(command)]
    if "dry-run" in flags:
        names.append(ident(command) + "_dry_run")
    if "json" in (flags.get("format", {}).get("enum") or ()):
        names += ["%s_%s" % (ident(command), ident(v)) for v in flags["format"]["enum"]
                  if v not in ("json", "text")]
    return names


class SurfaceTest(unittest.TestCase):
    """The generated modules hold everything _spec lists."""

    def test_formats(self):
        """Each format the program has is a module whose Document is the one open() gives."""
        self.assertEqual(sorted(_spec.FORMATS), documentdriver.version()["formats"])
        self.assertEqual(sorted(_spec.FORMATS), documentdriver.names())
        for table in (_spec.COMMANDS, _spec.TOPICS, _spec.OPS, _formats.DOCUMENTS):
            self.assertEqual(sorted(table), sorted(_spec.FORMATS))
        for name in _spec.FORMATS:
            self.assertIs(_formats.DOCUMENTS[name], module(name).Document)
            self.assertEqual((module(name).Document.format, module(name).Plan.format), (name, name))
        self.assertEqual(documentdriver.version()["contract"], _spec.CONTRACT)

    def test_commands_and_flags(self):
        """Each command is a method, and each visible flag a parameter of it."""
        for name, commands in _spec.COMMANDS.items():
            document = module(name).Document
            for command, facts in commands.items():
                flags = facts["flags"]
                for method in methods_of(command, flags):
                    with self.subTest(format=name, method=method):
                        params = set(inspect.signature(getattr(document, method)).parameters)
                        visible = {f for f, about in flags.items() if not about["hidden"]}
                        hidden = {f for f, about in flags.items() if about["hidden"]}
                        for flag in visible - IMPLIED_FLAGS - {"format"}:
                            self.assertIn(ident(flag), params)
                        for flag in hidden | IMPLIED_FLAGS | {"format"}:
                            self.assertNotIn(ident(flag), params)
                if facts["no_document"]:
                    for method in methods_of(command, flags):
                        with self.subTest(format=name, function=method):
                            self.assertTrue(callable(getattr(module(name), method)))

    def test_operations(self):
        """Each operation is a Plan method, required fields suffice, and no method is anything else."""
        for name, ops in _spec.OPS.items():
            plan_class = module(name).Plan
            for op in ops:
                with self.subTest(format=name, op=op):
                    plan = plan_class(**required(plan_class.__init__))
                    call = getattr(plan, ident(op))
                    self.assertIs(call(**required(call)), plan)
                    self.assertEqual([o["op"] for o in plan.ops], [op])
            own = {n for n in vars(plan_class) if not n.startswith("_") and n != "format"}
            self.assertEqual(own, {ident(op) for op in ops})

    def test_topics(self):
        """Each command, topic and operation has a help text."""
        for name in _spec.FORMATS:
            for topic in tuple(_spec.COMMANDS[name]) + _spec.TOPICS[name] + _spec.OPS[name]:
                with self.subTest(format=name, topic=topic):
                    self.assertTrue(module(name).help(topic).strip())

    def test_help_speaks_python(self):
        """No help, docstring or plan docstring says what only a command line takes."""
        for name in _spec.FORMATS:
            sdk = module(name)
            texts = {"overview": sdk.help()}
            topics = tuple(_spec.COMMANDS[name]) + _spec.TOPICS[name] + _spec.OPS[name]
            texts.update((topic, sdk.help(topic)) for topic in topics if topic != "schema")
            for owner in (sdk.Document, sdk.Plan):
                texts.update((str(call), call.__doc__ or "") for call in vars(owner).values() if callable(call))
            for topic, text in texts.items():
                with self.subTest(format=name, topic=topic):
                    self.assertNotRegex(text, COMMAND_LINE)

    def test_overview_example_runs(self):
        """The example of each overview runs, and the operations it names exist."""
        box = {"op": "object.add", "at": "page0", "geom": "rect", "box": [60, 60, 100, 50], "name": "Web"}
        deck = documentdriver.pptx.open(DECK)
        shape = next(o["id"] for o in deck.read(slide="slide1")["objects"] if o["kind"] == "shape" and o.get("html"))
        rename = {"op": "sheet.rename", "at": "sheet:Sheet1", "name": "Budget"}
        slide = {"op": "slide.add", "layout": "slideLayout7", "as": "s"}
        shape_of = {"op": "object.add", "at": "$s", "kind": "shape", "name": "API", "geom": "rect"}
        api = dict(shape_of, box=[90, 120, 120, 48], html="<p>API</p>")
        plans = {"pptx": {"ops": [slide, api]}, "vsdx": {"ops": [box]}, "xlsx": {"ops": [rename]}}
        inputs = {
            "docx": documentdriver.docx.create(html="<p>Mend teh roof.</p>"),
            "pptx": deck.apply({"ops": [{"op": "object.set", "at": shape, "name": "API"}]}),
            "vsdx": documentdriver.vsdx.create(plans["vsdx"]),
            "xlsx": documentdriver.xlsx.create(plans["xlsx"]),
        }
        for name, made in inputs.items():
            with self.subTest(format=name), tempfile.TemporaryDirectory() as folder:
                text = module(name).help()
                example = re.search(r"^doc = .*?\n\n", text, re.M | re.S).group()
                source = re.search(r'open\("(.*?)"\)', example).group(1)
                made.document.save(os.path.join(folder, source))
                for file in (source, "out." + name):
                    example = example.replace('"%s"' % file, repr(os.path.join(folder, file)))
                # What the comment on the first line gives as the other way to a document runs too.
                other = re.search(r"# or (.*)", example.split("\n")[0])
                self.assertEqual(other is not None, name in plans)
                starts = [example]
                if other:
                    starts.append("doc = %s\n%s" % (other.group(1), example.split("\n", 1)[1]))
                for start in starts:
                    scope = {name: module(name), "plan": plans.get(name)}
                    exec(start, scope)
                    self.assertTrue(scope["r"].written)
                    self.assertEqual(module(name).open(os.path.join(folder, "out." + name)).base, scope["r"].new_base)
                named = re.findall(r"\b[a-z]+\.[a-z_]+\b", text.split("Common operations:")[1])
                named = [op for op in named if not op.startswith(name)]
                self.assertGreater(len(named), 5)
                self.assertLessEqual(set(named), set(_spec.OPS[name]))

    def test_error_codes(self):
        """Each error code has an EngineError class, reachable by its code."""
        self.assertEqual(set(errors.BY_CODE), set(_spec.ERROR_CODES))
        for code, cls in errors.BY_CODE.items():
            with self.subTest(code=code):
                self.assertTrue(issubclass(cls, documentdriver.EngineError))
                self.assertIs(getattr(errors, cls.__name__), cls)

    def test_vocabulary(self):
        """No public name or signature of the SDK speaks of processes."""
        modules = [documentdriver, _engine, _results, _plan, _document, errors]
        modules += [module(name) for name in _spec.FORMATS]
        modules += [importlib.import_module("documentdriver.%s.plan" % name) for name in _spec.FORMATS]
        for mod in modules:
            for name, value in vars(mod).items():
                if name.startswith("_") or name in LOW_LEVEL or inspect.ismodule(value):
                    continue
                if (inspect.isclass(value) or inspect.isfunction(value)) and value.__module__ != mod.__name__:
                    continue  # imported: checked where it is defined, or private
                members = {name: value}
                if inspect.isclass(value) and value.__module__.startswith("documentdriver"):
                    members.update({"%s.%s" % (name, n): v for n, v in vars(value).items() if not n.startswith("_")})
                    members[name] = vars(value).get("__init__", value)  # an inherited one belongs to its class
                for path, member in members.items():
                    with self.subTest(module=mod.__name__, name=path):
                        self.assert_plain(path, member)

    def assert_plain(self, path, member):
        """Assert that a public name and, for a callable, its signature hold no process word."""
        if isinstance(member, (classmethod, staticmethod)):
            member = member.__func__
        text = path
        if inspect.isfunction(member):
            text += " " + " ".join(inspect.signature(member).parameters)
        for word in PROCESS_WORDS:
            self.assertNotIn(word, text.lower())

    def test_missing_methods(self):
        """A method that only other formats have is refused with what to use; any other name as Python does."""
        for fmt, cls in _formats.DOCUMENTS.items():
            others = {n for c in _formats.DOCUMENTS.values() for n in vars(c) if not n.startswith("_")}
            missing = {n for n in others if not hasattr(cls, n)}
            self.assertLessEqual(set(_help.INSTEAD[fmt]), missing, fmt)
        with documentdriver.open(DECK) as deck:
            self.assertFalse(hasattr(deck, "diff"))
            with self.assertRaisesRegex(AttributeError, r"a pptx document has no diff\(\): compare what `read\(\)` shows"):
                deck.diff(deck)
            with self.assertRaisesRegex(AttributeError, "'Document' object has no attribute 'nothing'"):
                deck.nothing

    def test_examples_are_calls(self):
        """The example of each operation's method makes the operation the program's help shows."""
        for fmt in _formats.DOCUMENTS:
            plans = importlib.import_module("documentdriver.%s.plan" % fmt)
            with open(os.path.join(ROOT, "docs", "examples", fmt + ".jsonl"), encoding="utf-8") as f:
                for line in f:
                    op = json.loads(line)
                    plan = plans.Plan(**({"change_mode": "direct"} if fmt == "docx" else {}))
                    method = getattr(plan, op["op"].replace(".", "_"))
                    call = re.search(r"^ *example:\n *(.*)$", method.__doc__, re.M).group(1)
                    eval(call, {"plan": plan})
                    self.assertEqual(plan.to_dict()["ops"], [op], call)


if __name__ == "__main__":
    unittest.main()
