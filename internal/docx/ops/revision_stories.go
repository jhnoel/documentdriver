package ops

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// revisionStoryParts lists the parts other than the main document that a
// revision operation's all covers (docs/contract.md, section 3: the same
// stories for revision.accept, revision.reject and
// revision.convert_to_formatting): the header and footer parts the
// sections of x use (view.ChromePartNames), then the footnotes and
// endnotes parts, each once.
func (env *Env) revisionStoryParts(snap *model.Package, x *model.XML) ([]string, error) {
	parts := view.ChromePartNames(snap, x)
	for _, rel := range []string{ctypes.RelFootnotes, ctypes.RelEndnotes} {
		part, ok, err := env.WS.NotesPart(rel)
		if err != nil {
			return nil, err
		}
		if ok && !slices.Contains(parts, part) {
			parts = append(parts, part)
		}
	}
	return parts, nil
}
