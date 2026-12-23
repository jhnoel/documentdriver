"""Plan: the base of each format's generated plan builder (docs/python-sdk-design.md, section 3).
"""

import json
from typing import Any, ClassVar, Dict, List, Mapping, Optional, Sequence, Tuple, TypeVar, Union

from ._names import check_methods
from ._types import Json

__all__ = ["Plan", "PlanInput", "plan_bytes"]

P = TypeVar("P", bound="Plan")

# One plan field as generated code passes it: its wire name and its value.
# None means the caller left it out, and it is not sent.
Field = Tuple[str, Any]


def _plain(value: Any) -> Any:
    """A copy of value in which every mapping is a dict and every other sequence a list, as JSON has them.

    The copy keeps a plan from changing with a list its caller reuses.
    Anything that is no container stays as it is. TypeError for a key
    that is no str, which json would turn into one silently.
    """
    if isinstance(value, Mapping):
        for key in value:
            if not isinstance(key, str):
                raise TypeError("documentdriver: a key in a plan must be a str, not %r" % (key,))
        return {key: _plain(item) for key, item in value.items()}
    if isinstance(value, Sequence) and not isinstance(value, (str, bytes, bytearray, memoryview)):
        return [_plain(item) for item in value]
    return value


def _copied(value: Any) -> Any:
    """_plain(value), with a value that holds itself (or nests past Python's limit) a ValueError."""
    try:
        return _plain(value)
    except RecursionError:
        raise ValueError("documentdriver: a plan value holds itself or is nested too deeply") from None


def _dumps(value: Any) -> str:
    """Compact JSON text; ValueError for a number or nesting JSON cannot hold, TypeError for another type."""
    try:
        return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
    except RecursionError:
        raise ValueError("documentdriver: a plan value is nested too deeply") from None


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

    def __init_subclass__(cls) -> None:
        """Have each method of a format's class say what to write for a keyword it has not."""
        super().__init_subclass__()
        check_methods(cls)

    def __init__(self, *, settings: Sequence[Field] = (), base: Optional[str] = None,
                 contract: Optional[int] = None) -> None:
        """Start an empty plan with the settings whose value is not None."""
        self._base = base
        self._contract = contract
        self._settings = {name: _copied(value) for name, value in settings if value is not None}
        self._ops: List[Dict[str, Any]] = []

    @property
    def ops(self) -> List[Dict[str, Any]]:
        """The operations so far, in order, as the JSON objects sent; the list itself, for inspection or raw edits."""
        return self._ops

    @property
    def base(self) -> Optional[str]:
        """The hash of the document the plan was written for, or None: the document as it is."""
        return self._base

    def add(self: P, op: Mapping[str, Json]) -> P:
        """Append one operation given as its JSON object ({"op": "text.replace", ...}), unchecked."""
        self._ops.append(_copied(op))
        return self

    def _op(self: P, name: str, *fields: Field) -> P:
        """Append the operation name with the fields whose value is not None, in the order given.

        Generated code calls this; the field names are the wire names.
        """
        op: Dict[str, Any] = {"op": name}
        op.update((field, _copied(value)) for field, value in fields if value is not None)
        self._ops.append(op)
        return self

    def to_dict(self) -> Dict[str, Any]:
        """Return the plan object: base and contract when set, the settings given, then ops."""
        plan: Dict[str, Any] = {}
        if self._base is not None:
            plan["base"] = self._base
        if self._contract is not None:
            plan["contract"] = self._contract
        plan.update(self._settings)
        plan["ops"] = list(self._ops)
        return plan

    def to_json(self) -> str:
        """Return the plan as compact JSON text, as it is sent to the program."""
        return _dumps(self.to_dict())

    def __len__(self) -> int:
        """The number of operations."""
        return len(self._ops)

    def __repr__(self) -> str:
        """The class and how many operations it holds."""
        return "<%s.%s, %d operations>" % (type(self).__module__, type(self).__qualname__, len(self._ops))


# What apply, dry_run and create take as a plan: a builder, the plan
# object, or its JSON text (str or UTF-8 bytes), sent as written.
PlanInput = Union[Plan, Mapping[str, Any], str, bytes]


def plan_bytes(plan: PlanInput, format: str) -> bytes:
    """Return the bytes to send for plan: JSON text as given, anything else as compact JSON.

    TypeError for a Plan of another format than `format`; ValueError for
    a value JSON cannot hold (NaN, an unpaired surrogate).
    """
    if isinstance(plan, Plan):
        if plan.format != format:
            raise TypeError("documentdriver: a %s plan cannot be used for a %s document"
                            % (plan.format or "format-less", format))
        return plan.to_json().encode("utf-8")
    if isinstance(plan, str):
        return plan.encode("utf-8")
    if isinstance(plan, (bytes, bytearray, memoryview)):
        return bytes(plan)
    if isinstance(plan, Mapping):
        return _dumps(_copied(plan)).encode("utf-8")
    raise TypeError("documentdriver: a plan must be a Plan, a mapping, or JSON text as str or bytes, not %s"
                    % type(plan).__name__)
