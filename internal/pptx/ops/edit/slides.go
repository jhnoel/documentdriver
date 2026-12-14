package edit

import (
	"path"
	"strings"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
)

// SlideName is a slide part's address as read shows it:
// /ppt/slides/slide3.xml is slide3.
func SlideName(part string) string { return strings.TrimSuffix(path.Base(part), ".xml") }

// PresentationRegion opens a region over the whole presentation part
// (the edit core's Workspace.Part) for the slide operations: its slide
// list, custom shows and sections may change through the region's
// structural verbs. The part has no shape tree, so the verifier holds
// it as a whole part; nothing else in it is changed by them.
func (w *Workspace) PresentationRegion() (*core.Handle, error) {
	pres, err := w.Presentation()
	if err != nil {
		return nil, err
	}
	return w.core.Part(pres)
}

// SlidesChanged forgets the slide list read so far, so that the next
// Slides or SlidePart reads the list as an operation that deleted or
// moved a slide left it.
func (w *Workspace) SlidesChanged() { w.listed, w.slides = false, nil }

// PartRegion opens a region over the whole of part (the edit core's
// Workspace.Part) for a slide operation that changes a part with no
// shape tree beside the presentation: the comment authors' lastIdx
// when slide.duplicate copies comments.
func (w *Workspace) PartRegion(part string) (*core.Handle, error) { return w.core.Part(part) }
