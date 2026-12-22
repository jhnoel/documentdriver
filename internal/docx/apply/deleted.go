package apply

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
)

// inputSections returns the handles of the sections of d that a body
// paragraph ends ("section:<paraId>", as read shows them): the
// boundaries the input had, before the plan.
func inputSections(d *model.Document) map[string]bool {
	out := map[string]bool{}
	ids := d.ParaIDs().IDs
	for _, s := range view.SectPrNodes(d.XML) {
		ppr := s.Parent()
		if ppr == nil || !model.IsW(ppr, "pPr") {
			continue // the body's own sectPr: section:final
		}
		if id, ok := ids[ppr.Parent()]; ok {
			out["section:"+id.ID] = true
		}
	}
	return out
}

// inputRemoved returns the addresses the operations deleted through
// their fields (removed, in operation order) as deleted lists them
// (docs/contract.md §4: what the input had, each once): a section
// boundary the input did not have (an earlier operation added it) is
// left out, and one removed again after being added back is listed
// once. Other addresses are kept as reported.
func inputRemoved(removed []string, sections map[string]bool) []string {
	out := make([]string, 0, len(removed))
	listed := map[string]bool{}
	for _, a := range removed {
		if strings.HasPrefix(a, "section:") {
			if !sections[a] || listed[a] {
				continue
			}
			listed[a] = true
		}
		out = append(out, a)
	}
	return out
}

// inputContent returns removed without the content of paragraphs the
// input did not have ("<paraId>/equation:1" of a paragraph an earlier
// operation inserted); has lists the paragraphs it had.
func inputContent(removed []string, has map[string]bool) []string {
	out := make([]string, 0, len(removed))
	for _, a := range removed {
		if p, _, ok := strings.Cut(a, "/"); !ok || has[p] {
			out = append(out, a)
		}
	}
	return out
}
