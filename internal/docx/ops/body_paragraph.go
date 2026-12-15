package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// bodyParagraph resolves a paragraph address for operation op, which
// edits paragraphs of the main document only (env.paragraph). An address
// read shows for a paragraph of another story (a header, footer,
// footnote, endnote or comment, which textParagraph finds) is refused by
// name, operation_failed at at naming the part, never not_found; an
// address found nowhere keeps env.paragraph's not_found.
func (env *Env) bodyParagraph(at ParagraphAddress, op string) (*tree.Node, string, error) {
	p, id, err := env.paragraph(at)
	if err == nil {
		return p, id, nil
	}
	if part, _, sid, serr := env.textParagraph(at); serr == nil && part != env.WS.DocumentPart() {
		return nil, "", reject("operation_failed", "at", "paragraph %s is in %s; %s takes paragraphs of the main document only", sid, strings.TrimPrefix(part, "/"), op)
	}
	return nil, "", err
}
