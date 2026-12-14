package build

import (
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// Linker returns the hyperlink allocator of part: the part's existing
// external hyperlinks by target, then each one added, so a link costs
// the same however many came before.
func Linker(ws *docxedit.Workspace, part string) func(string) (string, error) {
	var links map[string]string
	return func(href string) (string, error) {
		rels, err := ws.Package().Rels(part)
		if err != nil {
			return "", err
		}
		if links == nil {
			links = map[string]string{}
			for _, rel := range rels.All() {
				if _, seen := links[rel.Target]; !seen && ctypes.Is(rel.Type, ctypes.RelHyperlink) && rel.External() {
					links[rel.Target] = rel.ID
				}
			}
		}
		if id, ok := links[href]; ok {
			return id, nil
		}
		ws.Core().DeclarePart(rels.Name())
		id, err := rels.Add(ctypes.RelHyperlink, href, true)
		if err == nil {
			links[href] = id
		}
		return id, err
	}
}
