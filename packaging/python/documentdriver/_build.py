"""What this copy of the package is: a wheel's recorded facts, or a source checkout's.

A wheel carries _digests.py, written when it was built: the version, the
SHA-256 of the program, and the formats and commands it has. A source
checkout has none: DIGESTS is then empty, which is how binary() knows to
take the checkout's own build, and the formats and commands come from
the generated _spec.py.
"""

__all__ = ["VERSION", "DIGESTS", "TOOLS", "COMMANDS"]

try:
    from ._digests import COMMANDS, DIGESTS, TOOLS, VERSION
except ModuleNotFoundError:
    from . import _spec

    VERSION = "0.0.0"
    DIGESTS = {}
    TOOLS = list(_spec.FORMATS)
    COMMANDS = sorted({"help"}.union(*_spec.COMMANDS.values()))
