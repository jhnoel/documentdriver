package build

import (
	"strings"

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
		id, err := rels.Add(ws.RelType(ctypes.RelHyperlink), href, true)
		if err == nil {
			links[href] = id
		}
		return id, err
	}
}

// LinkSplitter returns the LinkAnchor of part (Options.LinkAnchor): read
// shows a link Word stores as a relationship plus a w:anchor as the
// target, "#" and the anchor, so an href is split back at its last "#"
// into the relationship target and the anchor. An href that is already
// the target of one of the part's external hyperlink relationships, or
// has nothing after its "#", is the target whole; an href that starts
// with "#" is an internal link (target "").
func LinkSplitter(ws *docxedit.Workspace, part string) func(string) (string, string) {
	var targets map[string]bool
	return func(href string) (string, string) {
		i := strings.LastIndexByte(href, '#')
		if i < 0 || i == len(href)-1 {
			return href, ""
		}
		if targets == nil {
			targets = map[string]bool{}
			if rels, err := ws.Package().Rels(part); err == nil {
				for _, rel := range rels.All() {
					if ctypes.Is(rel.Type, ctypes.RelHyperlink) && rel.External() {
						targets[rel.Target] = true
					}
				}
			}
		}
		if targets[href] {
			return href, ""
		}
		return href[:i], href[i+1:]
	}
}
