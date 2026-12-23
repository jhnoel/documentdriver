"""Checked by mypy, not run: what the published types take and refuse.

An ignored line is one the types refuse: mypy --strict fails on an ignore
that nothing needs.
"""

from typing import List

from documentdriver import docx, pptx, vsdx
from documentdriver.pptx.plan import Color, Line


def nested(deck: pptx.Document) -> None:
    """The objects a plan's fields hold."""
    colors: List[Color] = [
        {"hex": "#FF0000"},
        {"scheme": "accent1", "mods": [{"lumMod": 75000}, "inv"], "hex": "#112233"},
        {"hsl": [0, 1, 2]},
        {"type": "gradFill"},
    ]
    lines: List[Line] = [{}, {"w": 2, "color": colors[0], "dash": "sysDash", "tail": "triangle w=med len=lg"}]
    plan = pptx.Plan()
    plan.object_set(at="slide1/s4", fill=colors[0], line=lines[1], text={"insets": {"top": 4}})
    plan.object_set(at="slide1/s4", fill="none", line="none", adj={"adj": 5})
    vsdx.Plan().object_set(at="page0/s1", line={"color": "#FF0000", "begin": "dot", "end": {"arrow": "triangle"}})
    plan.object_set(at="slide1/s4", fill="#FF0000")  # type: ignore[arg-type]
    plan.object_set(at="slide1/s4", fill={"color": "red"})  # type: ignore[arg-type]
    plan.object_set(at="slide1/s4", fill={"scheme": "accent9"})  # type: ignore[arg-type]
    plan.object_set(at="slide1/s4", line={"width": 2})  # type: ignore[arg-type]
    plan.object_set(at="slide1/s4", line={"dash": "dashed"})  # type: ignore[arg-type]


def closed(deck: pptx.Document) -> None:
    """Closed lists, required flags, and an address that is text or a list."""
    plan = docx.Plan(change_mode="direct")
    plan.paragraph_delete(at=["0A1B2C3D"]).paragraph_delete(at=("0A1B2C3D",))
    plan.paragraph_delete(at="0A1B2C3D")
    plan.paragraph_delete(at=5)  # type: ignore[arg-type]
    plan.paragraph_format(at="0A1B2C3D", clear=["style"])
    plan.paragraph_format(at="0A1B2C3D", clear=["styl"])  # type: ignore[list-item]
    vsdx.Plan().object_add(at="page0", kind="connector")
    vsdx.Plan().object_add(at="page0", kind="shape")  # type: ignore[arg-type]
    deck.render(slide="slide1")
    deck.render("slide1")
    deck.read("slide1", units="pt")
    deck.render()  # type: ignore[call-arg]
