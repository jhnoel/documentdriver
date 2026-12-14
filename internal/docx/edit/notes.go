package edit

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
