"""Engine: the settings a document's calls run with (docs/python-sdk-design.md, section 5).

Interface stub: chunk RUNTIME implements it. The signatures are normative.
"""

from typing import Any, Dict, Mapping, Optional, Sequence

from ._run import STDOUT_CAP
from ._transport import Transport
from ._types import Source

__all__ = ["Engine", "ENGINE_TIMEOUT", "INHERITED"]

# Seconds one call may take. Longer than the 120 s the program gives
# LibreOffice (render, recalc), so its own error arrives first.
ENGINE_TIMEOUT = 180.0

# The environment variables the program inherits when they are set: where
# it looks for LibreOffice and a PDF rasteriser.
INHERITED = ("PATH", "DD_SOFFICE", "PPTX_SOFFICE", "HOME")


class Engine:
    """Settings for a document's calls; immutable, safe to share between threads.

    timeout: seconds one call may take (EngineTimeout past it).
    max_result: the most bytes one result may hold (EngineFailure past it).
    inherit: names of environment variables the program inherits from
    os.environ when set. env: further variables, set as given. Nothing
    else of the caller's environment reaches the program. They are
    settings of the engine, not of one call.
    scratch: the directory the SDK keeps its private files in (document
    snapshots and working files, each in a directory of mode 0700); None
    is tempfile's default.
    binary: the program to use; None is the one this package ships,
    checked against its recorded SHA-256. A path given here is used as
    it is, unchecked.
    """

    timeout: float
    max_result: int
    inherit: Sequence[str]
    env: Mapping[str, str]
    scratch: Optional[str]
    binary: Optional[str]

    def __init__(self, *, timeout: float = ENGINE_TIMEOUT, max_result: int = STDOUT_CAP,
                 inherit: Sequence[str] = INHERITED, env: Optional[Mapping[str, str]] = None,
                 scratch: Optional[str] = None, binary: Optional[str] = None) -> None:
        raise NotImplementedError

    def _transport(self) -> Transport:
        """Return the transport this engine's calls go through, built on first use from its settings.

        Private: the only way the SDK reaches the program. Tests replace
        it to record requests.
        """
        raise NotImplementedError

    def replace(self, **changes: Any) -> "Engine":
        """Return a copy with the given settings changed (the keywords of Engine())."""
        raise NotImplementedError

    def version(self) -> Dict[str, Any]:
        """Return the program's version object: {"tool", "version", "contract", "formats"}."""
        raise NotImplementedError

    def help(self, format: Optional[str] = None, topic: Optional[str] = None) -> str:
        """Return the program's help text, or a format's.

        topic is a command, a help topic (ops, html, ...) or an operation's
        name. A topic without a format is refused (UsageError).
        """
        raise NotImplementedError

    def recognise(self, source: Source) -> str:
        """Return the format the document states ("docx", "pptx", "vsdx" or "xlsx").

        The program decides, from the content type of the package's main
        part; the SDK never looks at a file name. Raises the program's
        error for a file that is no package (InvalidDocumentError) or
        states no format the program knows (UsageError).
        """
        raise NotImplementedError
