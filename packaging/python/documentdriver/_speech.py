"""The program's hints in the SDK's words: a call in place of a command line."""

import re
from typing import Any, Dict, List

__all__ = ["spoken", "suggested"]

# A flag, with its value where one stands before the end of a command line.
_FLAG = r"--[a-z][a-z-]*"
_LINE = re.compile(r"`?\bdocumentdriver(?: (docx|pptx|vsdx|xlsx))? ([a-z]+)((?: (?:<\w+>|%s(?: \w+(?=`| --))?))*)"
                   r"((?<=help)(?: [a-z][\w.]*(?=[ `]))+)?`?" % _FLAG)


def _name(flag: str) -> str:
    """The keyword of a flag: --ignore-case is ignore_case."""
    return flag.lstrip("-").replace("-", "_")


def _call(line: "re.Match[str]") -> str:
    """The call that does what a command line does."""
    format, command, rest, topics = line.groups()
    on = "doc" if format and command not in ("help", "create") else format or "documentdriver"
    args = ['"%s"' % topic for topic in (topics or "").split()]
    words = rest.split()
    for i, word in enumerate(words):
        if word.startswith("<"):
            args += [word[1:-1]] if word != "<file>" else []  # the document is what the method is called on
        elif word.startswith("--"):
            value = words[i + 1] if i + 1 < len(words) and words[i + 1][0] not in "<-" else None
            args.append("%s=%s" % (_name(word), "True" if value is None else '"%s"' % value))
    return "`%s.%s(%s)`" % (on, command, ", ".join(args))


def _hint(text: str) -> str:
    """A hint with calls for its command lines and keywords for its flags."""
    return re.sub(r"(?<![\w-])" + _FLAG, lambda flag: _name(flag[0]), _LINE.sub(_call, text))


def spoken(errors: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
    """The errors of a refusal, each hint and suggestion in the SDK's words."""
    said = []
    for e in errors:
        e = dict(e)
        if isinstance(e.get("hint"), str):
            e["hint"] = _hint(e["hint"])
        if isinstance(e.get("suggestions"), list):
            e["suggestions"] = [{k: _hint(v) for k, v in s.items()} for s in e["suggestions"]]
        said.append(e)
    return said


def suggested(error: Dict[str, Any]) -> str:
    """The suggestions of an error, a line for each: its name, how it is used and what it is."""
    return "".join("\n  " + ": ".join(filter(None, (s.get("name"), s.get("usage"), s.get("caption"))))
                   for s in error.get("suggestions") or ())
