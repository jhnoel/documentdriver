package ops

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// The drawing hyperlink rename kernel (ruling C8): pure.

// DrawingLink is one internal hyperlink of a drawing: the drawing part
// whose relationships hold it, the relationship id, and Location, the
// relationship's target after "#" ("Budget!A1"). Shadowed marks a
// relationship whose id an earlier relationship of the same part also
// has, so that the id does not address it.
type DrawingLink struct {
	Drawing, ID, Location string
	Shadowed              bool
}

// RenameDrawingLinks returns the links whose location the rename of
// sheet old to name changes, each with its new Location (RenameChecked:
// quotes added or removed only as the new name requires). A location
// that names old and does not lex cleanly refuses, as does a shadowed
// link that names old (its id would rewrite another relationship): both
// operation_failed at at, the detail naming the link. A link that names
// nothing the rename changes is left out.
func RenameDrawingLinks(links []DrawingLink, old, name string) ([]DrawingLink, error) {
	var out []DrawingLink
	for _, l := range links {
		loc, ok := RenameChecked(l.Location, old, name)
		if !ok {
			return nil, &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet rename refused",
				Detail: fmt.Sprintf("a drawing hyperlink to %q does not lex cleanly and names sheet %q, so it cannot be renamed", l.Location, old)}
		}
		if loc == l.Location {
			continue
		}
		if l.Shadowed {
			return nil, &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet rename refused",
				Detail: fmt.Sprintf("a drawing hyperlink to %q names sheet %q, and its relationship id %s is not unique in its part, so it cannot be renamed", l.Location, old, l.ID)}
		}
		l.Location = loc
		out = append(out, l)
	}
	return out, nil
}
