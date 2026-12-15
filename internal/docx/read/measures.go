package read

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// measureRels are the relationship types of the main document's parts
// whose lengths read shows beside its own and the styles': headers,
// footers, footnotes and endnotes.
var measureRels = []string{ctypes.RelHeader, ctypes.RelFooter, ctypes.RelFootnotes, ctypes.RelEndnotes}

// noteMeasureFaults notes, at each part read shows lengths from (the
// main document, its styles, headers, footers and notes), every length
// or percentage left out because its value is in no form its schema
// type allows (view.MeasureFaults).
func noteMeasureFaults(st *model.Document) {
	pkg := st.Pkg
	main := pkg.DocumentPartName()
	note := func(name string, x *model.XML) {
		if x == nil {
			return
		}
		for _, r := range view.MeasureFaults(x.Root()) {
			pkg.Note(name, r)
		}
	}
	note(main, st.XML)
	if x, ok := pkg.Part(pkg.StylesPartName()); ok {
		note(pkg.StylesPartName(), x)
	}
	seen := map[string]bool{}
	for _, r := range pkg.Rels(main) {
		if r.External() {
			continue
		}
		for _, t := range measureRels {
			if !ctypes.Is(r.Type, t) {
				continue
			}
			name := model.ResolveRelTarget(main, r.Target)
			if seen[name] {
				break
			}
			seen[name] = true
			if x, ok := pkg.Part(name); ok {
				note(name, x)
			}
			break
		}
	}
}
