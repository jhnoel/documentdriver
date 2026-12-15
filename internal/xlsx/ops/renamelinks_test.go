package ops

import (
	"errors"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestRenameDrawingLinks is RenameDrawingLinks' rows (ruling C8): only
// the links whose location names the old sheet come back, rewritten
// with the quotes the new name needs; a location naming the sheet that
// does not lex cleanly, and a shadowed link naming it, refuse
// (operation_failed at at); one that does not lex but names no sheet
// the rename changes is left out.
func TestRenameDrawingLinks(t *testing.T) {
	const d = "/xl/drawings/drawing1.xml"
	links := []DrawingLink{
		{Drawing: d, ID: "rId1", Location: "Old!A1"},
		{Drawing: d, ID: "rId2", Location: "Other!A1"},
		{Drawing: d, ID: "rId3", Location: "'Old'!$B$2:$C$3"},
		{Drawing: d, ID: "rId4", Location: "Else!A1)"},
		{Drawing: d, ID: "rId1", Location: "Other!B1", Shadowed: true},
	}
	got, err := RenameDrawingLinks(links, "Old", "New Name")
	if err != nil {
		t.Fatal(err)
	}
	want := []DrawingLink{
		{Drawing: d, ID: "rId1", Location: "'New Name'!A1"},
		{Drawing: d, ID: "rId3", Location: "'New Name'!$B$2:$C$3"},
	}
	if !slices.Equal(got, want) {
		t.Errorf("got %+v\nwant %+v", got, want)
	}
	for _, bad := range []DrawingLink{
		{Drawing: d, ID: "rId5", Location: "Old!A1)"},
		{Drawing: d, ID: "rId1", Location: "Old!A1", Shadowed: true},
	} {
		_, err := RenameDrawingLinks([]DrawingLink{bad}, "Old", "New")
		var r *Rejection
		if !errors.As(err, &r) || r.Code != cli.CodeOperationFailed || r.Field != "at" {
			t.Errorf("%+v: err = %v, want operation_failed at at", bad, err)
		}
	}
}
