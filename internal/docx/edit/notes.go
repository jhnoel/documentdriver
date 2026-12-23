package edit

import "github.com/jhnoel/documentdriver/internal/ooxml/ctypes"

// NotesPart returns the main document's notes part of relationship type
// rel (ctypes.RelFootnotes or ctypes.RelEndnotes: the first part its
// relationships of that type name that the package holds), and false
// when it has none.
func (w *Workspace) NotesPart(rel string) (string, bool, error) {
	parts, err := w.relatedParts(rel)
	if err != nil || len(parts) == 0 {
		return "", false, err
	}
	return parts[0], true, nil
}

// MissingPart returns an *UnreadablePartError when the main document
// has a relationship of type rel (a notes, comment or numbering part's)
// whose part the package does not hold, and nil otherwise: adding a part
// beside it would add a second relationship of the type, a new defect,
// so the part is the operation's unreadable target.
func (w *Workspace) MissingPart(rel string) error {
	rels, err := w.pkg.Rels(w.doc)
	if err != nil {
		return err
	}
	for _, r := range rels.All() {
		if r.External() || !ctypes.Is(r.Type, rel) {
			continue
		}
		if name, err := rels.TargetPart(r); err == nil && !w.pkg.Has(name) {
			return &UnreadablePartError{Part: name, Why: "is missing, though the main document's relationships name it"}
		}
	}
	return nil
}
