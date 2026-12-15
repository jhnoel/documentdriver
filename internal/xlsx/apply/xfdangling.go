package apply

import (
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/integrity"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// xfDangling returns the cellXfs indices past the list that a cell,
// row or column style of input's worksheets parts names, read from the
// integrity check of those parts (each style is checked against the
// list there, so nothing scans sheetData a second time): the
// worksheet.style-range findings' keys, each with the first instance's
// detail. A finding whose key the check dropped (more distinct values
// in a part than it keeps) sets XFMore; a value that is not an index
// names no entry an append could take. The append guard asks for it
// once, at the plan's first cellXfs append (edit.Workspace.SetDangling;
// ruling C18).
func xfDangling(input []byte, parts []string) edit.Dangling {
	f := integrity.CheckScoped(input, integrity.Scope{Parts: parts})
	d := edit.Dangling{XF: map[int]string{}}
	for _, k := range f.Kinds() {
		if k.Kind != integrity.WorksheetStyle {
			continue
		}
		if k.Key == "" {
			d.XFMore = "in " + k.Part
			continue
		}
		if i, ok := sml.ParseIndex(k.Key); ok {
			d.XF[i] = ""
		}
	}
	for _, in := range f.Instances() {
		if in.Kind != integrity.WorksheetStyle {
			continue
		}
		if i, ok := sml.ParseIndex(in.Key); ok && d.XF[i] == "" {
			d.XF[i] = in.Detail
		}
	}
	return d
}
