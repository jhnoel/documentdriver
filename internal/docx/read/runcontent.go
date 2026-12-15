package read

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
)

// outsideRunNote is the note at a paragraph holding run content outside
// a run, which read does not show and find does not count (ruling B76
// (d), contract §10).
const outsideRunNote = "content outside a run is not shown"

// noteOutsideRuns notes, once at each, the addressed paragraphs of the
// body and of the headers, footers and notes that hold run content
// outside a run (model.HasContentOutsideRun). The bytes stay as they are.
func noteOutsideRuns(st *model.Document) {
	ids := st.ParaIDs().IDs
	for _, p := range st.XML.Paragraphs() {
		if id, ok := ids[p.Node]; ok && model.HasContentOutsideRun(p.Node) {
			st.Pkg.Note(id.ID, outsideRunNote)
		}
	}
	for _, p := range view.StoryParagraphs(st) {
		if !p.Comment && model.HasContentOutsideRun(p.Node) {
			st.Pkg.Note(p.ID, outsideRunNote)
		}
	}
}
