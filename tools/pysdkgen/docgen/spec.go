package docgen

import (
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// specModule returns _spec.py: the contract version, the formats, the
// error codes and each format's commands, help topics and operations as
// data.
func specModule(formats []tables.Format, codes []string) string {
	var names []string
	var commands, topics, ops strings.Builder
	for _, f := range formats {
		names = append(names, f.Name)
		key := "    " + pytext.Quote(f.Name) + ": "
		commands.WriteString(key + "{\n")
		for _, c := range f.App.Commands {
			if !c.Hidden {
				commands.WriteString(commandSpec(c))
			}
		}
		commands.WriteString("    },\n")
		topics.WriteString(key + strTuple(slices.Sorted(maps.Keys(f.App.Topics))) + ",\n")
		ops.WriteString(key + "(\n")
		for _, op := range f.Ops {
			ops.WriteString("        " + pytext.Quote(op.Name) + ",\n")
		}
		ops.WriteString("    ),\n")
	}
	return marker + pytext.Doc("", `The program's surface as data: what the generated modules were made from.

COMMANDS maps a format and a command to its positional arguments (args,
then optional), whether its result is JSON (json), whether it takes no
document (no_document), and its flags by name without the dashes: value
is what help calls the flag's value ("" for a flag that takes none), enum
its allowed values (empty when they are not enumerated). Hidden flags are
outside the contract. --pretty, which every JSON command takes, and
--help are not listed.`) + fmt.Sprintf(`
from typing import Any, Dict, Tuple

__all__ = ["CONTRACT", "FORMATS", "ERROR_CODES", "COMMANDS", "TOPICS", "OPS"]

CONTRACT: int = %d

FORMATS: Tuple[str, ...] = %s

ERROR_CODES: Tuple[str, ...] = (
%s)

COMMANDS: Dict[str, Dict[str, Dict[str, Any]]] = {
%s}

TOPICS: Dict[str, Tuple[str, ...]] = {
%s}

OPS: Dict[str, Tuple[str, ...]] = {
%s}
`, cli.Contract, strTuple(names), strLines(codes), commands.String(), topics.String(), ops.String())
}

// strLines returns values as the lines of a tuple, one string each.
func strLines(values []string) string {
	var b strings.Builder
	for _, v := range values {
		b.WriteString("    " + pytext.Quote(v) + ",\n")
	}
	return b.String()
}

// commandSpec returns the entry of command c in _spec.COMMANDS.
func commandSpec(c *cli.Command) string {
	var b strings.Builder
	fmt.Fprintf(&b, "        %s: {\n", pytext.Quote(c.Name))
	fmt.Fprintf(&b, "            \"args\": %s,\n", strTuple(c.Args))
	fmt.Fprintf(&b, "            \"optional\": %s,\n", strTuple(c.Optional))
	fmt.Fprintf(&b, "            \"json\": %s,\n", pyBool(c.JSON))
	fmt.Fprintf(&b, "            \"no_document\": %s,\n", pyBool(c.NoDocument))
	if len(c.Flags) == 0 {
		b.WriteString("            \"flags\": {},\n")
	} else {
		b.WriteString("            \"flags\": {\n")
		for _, f := range c.Flags {
			fmt.Fprintf(&b, "                %s: {\"value\": %s, \"enum\": %s, \"hidden\": %s, \"required\": %s},\n",
				pytext.Quote(f.Name), pytext.Quote(f.Value), strTuple(f.Enum), pyBool(f.Hidden), pyBool(f.Required))
		}
		b.WriteString("            },\n")
	}
	b.WriteString("        },\n")
	return b.String()
}

// strTuple returns values as a Python tuple of string literals.
func strTuple(values []string) string {
	quoted := make([]string, len(values))
	for i, v := range values {
		quoted[i] = pytext.Quote(v)
	}
	return strings.Join(tuple(quoted), ", ")
}

// pyBool returns v as a Python literal.
func pyBool(v bool) string {
	if v {
		return "True"
	}
	return "False"
}

// formatsModule returns _formats.py: each format's Document class.
func formatsModule(formats []tables.Format) string {
	var names, entries strings.Builder
	for i, f := range formats {
		if i > 0 {
			names.WriteString(", ")
		}
		names.WriteString(f.Name)
		fmt.Fprintf(&entries, "    %s: %s.Document,\n", pytext.Quote(f.Name), f.Name)
	}
	return marker + pytext.Doc("", "Each format's Document class. It imports every format package, so it is imported on first use.") + `
from typing import Dict, Type

from . import ` + names.String() + `
from ._document import Document

__all__ = ["DOCUMENTS"]

DOCUMENTS: Dict[str, Type[Document]] = {
` + entries.String() + "}\n"
}
