package edit

import "github.com/jhnoel/documentdriver/internal/ooxml/ctypes"

// FootnotesPart returns the main document's footnotes part (the first
// its relationships name that the package holds), and false when it has
// none.
func (w *Workspace) FootnotesPart() (string, bool, error) {
	parts, err := w.relatedParts(ctypes.RelFootnotes)
	if err != nil || len(parts) == 0 {
		return "", false, err
	}
	return parts[0], true, nil
}
