"""Plan: the base of each format's generated plan builder (docs/python-sdk-design.md, section 3).

Interface stub: chunk RUNTIME implements it. The signatures are normative.
"""

from typing import Any, ClassVar, Dict, List, Mapping, Optional, Sequence, Tuple, TypeVar, Union

from ._types import Json

__all__ = ["Plan", "PlanInput", "plan_bytes"]

P = TypeVar("P", bound="Plan")

# One plan field as generated code passes it: its wire name and its value.
# None means the caller left it out, and it is not sent.
Field = Tuple[str, Any]


class Plan:
    """An ordered list of operations and the plan-wide settings (contract, section 3).

    A format's builder (documentdriver.docx.Plan, ...) subclasses this
    with one method per operation; each appends the operation and
    returns the plan. Nothing is checked here: the program checks a plan
    when it is applied, and reports every fault it can find without the
    document together. A plan is mutable and not safe to share between
    threads while it is being built.
    """

    format: ClassVar[str] = ""

    def __init__(self, *, settings: Sequence[Field] = (), base: Optional[str] = None,
                 contract: Optional[int] = None) -> None:
        raise NotImplementedError

    @property
    def ops(self) -> List[Dict[str, Any]]:
        """The operations so far, in order, as the JSON objects sent; the list itself, for inspection or raw edits."""
        raise NotImplementedError

    @property
    def base(self) -> Optional[str]:
        """The hash of the document the plan was written for, or None: the document as it is."""
        raise NotImplementedError

    def add(self: P, op: Mapping[str, Json]) -> P:
        """Append one operation given as its JSON object ({"op": "text.replace", ...}), unchecked."""
        raise NotImplementedError

    def _op(self: P, name: str, *fields: Field) -> P:
        """Append the operation name with the fields whose value is not None, in the order given.

        Generated code calls this; the field names are the wire names.
        """
        raise NotImplementedError

    def to_dict(self) -> Dict[str, Any]:
        """Return the plan object: base and contract when set, the settings given, then ops."""
        raise NotImplementedError

    def to_json(self) -> str:
        """Return the plan as compact JSON text, as it is sent to the program."""
        raise NotImplementedError

    def __len__(self) -> int:
        """The number of operations."""
        raise NotImplementedError


# What apply, dry_run and create take as a plan: a builder, the plan
# object, or its JSON text (str or UTF-8 bytes), sent as written.
PlanInput = Union[Plan, Mapping[str, Any], str, bytes]


def plan_bytes(plan: PlanInput, format: str) -> bytes:
    """Return the bytes to send for plan: JSON text as given, anything else as compact JSON.

    TypeError for a Plan of another format than `format`; ValueError for
    a value JSON cannot hold (NaN, an unpaired surrogate).
    """
    raise NotImplementedError
