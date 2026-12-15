package ops

import "github.com/jhnoel/documentdriver/internal/docx/view"

// partReads are the reads an operation that replaces paragraphs of one
// part makes for every paragraph, each made once, when first asked for:
// the styles (view.LoadStyles of the read model) and the part's
// relationship targets by id (linkHrefs). An operation that replaces
// many paragraphs (header.set paired with its story, keepStory) shares
// one, so it reads the styles part and the part's relationships once,
// not once per paragraph. Neither changes while the operation compares
// and replaces paragraphs: the relationships it adds are for new links,
// which no old paragraph names.
type partReads struct {
	env      *Env
	part     string
	loaded   *view.Styles
	targets  map[string]string
	hrefsErr error
	hrefsOK  bool
}

// partReads returns the reads of part, none made yet.
func (env *Env) partReads(part string) *partReads {
	return &partReads{env: env, part: part}
}

// styles returns the document's styles, loaded on the first call.
func (r *partReads) styles() *view.Styles {
	if r.loaded == nil {
		r.loaded = view.LoadStyles(r.env.ReadModel())
	}
	return r.loaded
}

// hrefs returns the part's relationship targets by id (linkHrefs), read
// on the first call.
func (r *partReads) hrefs() (map[string]string, error) {
	if !r.hrefsOK {
		r.targets, r.hrefsErr = r.env.linkHrefs(r.part)
		r.hrefsOK = true
	}
	return r.targets, r.hrefsErr
}
