"""What a call says to a keyword it does not have: the one to write, or what to do instead."""

import functools
import inspect
from typing import Any, Callable, Sequence, TypeVar

__all__ = ["check_methods"]

C = TypeVar("C", bound=Callable[..., Any])

# First arguments that are content; any other is an address.
_CONTENT = ("query", "plan", "html", "other")

# What the command line has and a method has not, and what to do instead.
_INSTEAD = {
    "pretty": "a result is a mapping: json.dumps(dict(result), indent=1) prints it",
    "regex": "it looks for the text as it is, not for a pattern",
}


def _advice(method: str, name: str, names: Sequence[str]) -> str:
    """What to write in place of a keyword."""
    plain = name.replace("_", "").lower()
    for known in names:
        if known.replace("_", "").lower() == plain:
            return "write " + known
    if method in ("apply", "create"):
        if plain in ("o", "out", "output"):
            return "the result's document has save(path)"
        if plain == "dryrun":
            return "%s_dry_run() makes no document" % method
    return _INSTEAD.get(plain) or "it has " + ", ".join(names)


def checked(method: C) -> C:
    """method, refusing a keyword it has not with the one to write.

    at= names its first argument as well when that is an address.
    """
    code = method.__code__
    if code.co_flags & inspect.CO_VARKEYWORDS:
        return method
    names = code.co_varnames[1:code.co_argcount + code.co_kwonlyargcount]
    known = frozenset(names)
    address = names[0] if code.co_argcount > 1 and names[0] not in _CONTENT else None

    @functools.wraps(method)
    def call(self: Any, *args: Any, **given: Any) -> Any:
        """Call the method when it has every keyword."""
        if not given.keys() <= known:
            if address and not args and address not in given and "at" in given:
                given[address] = given.pop("at")
            for name in given:
                if name not in known:
                    raise TypeError("%s() has no argument %s: %s"
                                    % (method.__name__, name, _advice(method.__name__, name, names)))
        return method(self, *args, **given)

    return call  # type: ignore[return-value]


def check_methods(cls: type) -> None:
    """Check the keywords of the methods a generated class defines."""
    for name, method in list(vars(cls).items()):
        if inspect.isfunction(method) and not name.startswith("_"):
            setattr(cls, name, checked(method))
