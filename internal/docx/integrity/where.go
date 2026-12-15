package integrity

// Where returns where an occurrence's element is, for a reader of the
// part's bytes: the element's name as the part writes it (w:ins) and the
// byte offset in the part where its start tag begins. node is an index
// from Instance.Nodes. ok is false when the part was not kept, has no
// such element, or was parsed rewritten (transcoded, or a fault
// corrected), so that offsets in it are not offsets in the part.
func (f *Findings) Where(part string, node int) (name string, offset int, ok bool) {
	d := f.docs[part]
	if d == nil || d.starts == nil {
		return "", 0, false
	}
	e := d.at(node)
	if e == nil || node >= len(d.starts) {
		return "", 0, false
	}
	name = e.local
	if e.prefix != "" {
		name = e.prefix + ":" + e.local
	}
	return name, d.starts[node], true
}
