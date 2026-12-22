"""What the SDK's calls return (docs/python-sdk-design.md, section 3).

Interface stub: chunk RUNTIME implements it. The signatures are normative.

A result is the program's JSON object, read-only, with a few properties
for the keys the contract (docs/contract.md, section 4) gives every
result of its kind. A property never invents a value: it is the key's
value, or None when the result has no such key. Keys the SDK does not
know stay reachable by subscript and in raw.
"""

import os
from typing import Any, Dict, Generic, Iterator, List, Mapping, Optional, TypeVar, Union

__all__ = ["Result", "EditResult", "Applied", "Created", "Output"]

D = TypeVar("D")


class Result(Mapping[str, Any]):
    """One JSON result of the program: a read-only mapping of its keys."""

    def __init__(self, data: Dict[str, Any]) -> None:
        raise NotImplementedError

    def __getitem__(self, key: str) -> Any:
        raise NotImplementedError

    def __iter__(self) -> Iterator[str]:
        raise NotImplementedError

    def __len__(self) -> int:
        raise NotImplementedError

    @property
    def raw(self) -> Dict[str, Any]:
        """The parsed JSON object itself."""
        raise NotImplementedError

    @property
    def format(self) -> str:
        """The format the command ran as: "docx", "pptx", "vsdx" or "xlsx"."""
        raise NotImplementedError

    @property
    def base(self) -> Optional[str]:
        """The hash of the document read ("sha256:..."), or None when the result has none."""
        raise NotImplementedError

    @property
    def notes(self) -> Optional[List[Dict[str, Any]]]:
        """What the program left out or could not read, [{"at", "reason"}]; [] means complete."""
        raise NotImplementedError


class EditResult(Result):
    """The edit result of apply, create and their dry runs (contract, section 4)."""

    @property
    def dry_run(self) -> bool:
        """True when the call was a dry run."""
        raise NotImplementedError

    @property
    def written(self) -> bool:
        """True when a file was written: the result has "saved". False on a dry run and for a no-op."""
        raise NotImplementedError

    @property
    def new_base(self) -> Optional[str]:
        """The hash of the document written; equal to base for a no-op; None on a dry run."""
        raise NotImplementedError

    @property
    def aliases(self) -> Optional[Dict[str, str]]:
        """Each `as` name and the address it got."""
        raise NotImplementedError

    @property
    def changed(self) -> Optional[List[Any]]:
        """Every new or changed unit: as read shows it, or its address with changed="ids"."""
        raise NotImplementedError

    @property
    def deleted(self) -> Optional[List[str]]:
        """Addresses the input had that no longer exist."""
        raise NotImplementedError

    @property
    def hazards(self) -> Optional[List[Dict[str, Any]]]:
        """Where the document now contradicts itself, [{"kind", "id", "detail", "new"}]."""
        raise NotImplementedError

    @property
    def parts(self) -> Optional[List[str]]:
        """The package parts whose bytes differ from the input's."""
        raise NotImplementedError


class Applied(EditResult, Generic[D]):
    """The result of apply, with the document after the plan.

    document is a new snapshot when the plan changed something. For a
    no-op (written is False) the program writes nothing, and document is
    the one the plan was applied to.
    """

    def __init__(self, data: Dict[str, Any], document: D) -> None:
        raise NotImplementedError

    @property
    def document(self) -> D:
        """The document as the plan left it."""
        raise NotImplementedError


class Created(EditResult, Generic[D]):
    """The result of create, with the new document."""

    def __init__(self, data: Dict[str, Any], document: D) -> None:
        raise NotImplementedError

    @property
    def document(self) -> D:
        """The new document."""
        raise NotImplementedError


class Output(Result):
    """The result of a command that writes a file (render, media), with the file's bytes."""

    def __init__(self, data: Dict[str, Any], content: bytes) -> None:
        raise NotImplementedError

    @property
    def content(self) -> bytes:
        """The bytes of the file the program wrote."""
        raise NotImplementedError

    def save(self, path: Union[str, "os.PathLike[str]"]) -> None:
        """Write content to path, replacing it atomically."""
        raise NotImplementedError
