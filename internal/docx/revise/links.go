package revise

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// emptiedLinks removes the hyperlinks that held a settled content wrapper
// and now hold nothing but range markers (Options.DropEmptiedLinks): the
// markers move just before the hyperlink, which goes. A hyperlink that
// was empty before settling, or that holds anything else, stays.
func (s *settler) emptiedLinks(*tree.Node) error {
	seen := map[*tree.Node]bool{}
	for _, hl := range s.links {
		if seen[hl] || !attached(hl) {
			continue
		}
		seen[hl] = true
		var markers []*tree.Node
		empty := true
		for c := hl.FirstElement(); c != nil; c = model.NextElement(c) {
			if !isRangeMarker(c) {
				empty = false
				break
			}
			markers = append(markers, c)
		}
		if !empty {
			continue
		}
		for _, m := range markers {
			if err := s.h.PutBefore(m, hl); err != nil {
				return wrap(err)
			}
		}
		if err := s.remove(hl); err != nil {
			return err
		}
	}
	return nil
}
