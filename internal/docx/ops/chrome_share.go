package ops

import (
	"bytes"
	"errors"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// A header or footer part may be named by several references: two
// sections that show the same footer (section.set_boundary splits a
// section so), or two kinds of one section. header.set, footer.set and
// their delete operations name one section's story, so before one
// changes such a part the section gets a copy of its own
// (docxedit.CopyStory), and the others keep what they show. A section
// without a reference is another matter: it inherits the previous
// section's story, and follows it.

// sharedStory reports whether another header or footer reference of the
// document than ref names part.
func (env *Env) sharedStory(ref *tree.Node, part string) (bool, error) {
	rels, err := env.WS.Package().Rels(env.WS.DocumentPart())
	if err != nil {
		return false, err
	}
	ids := map[string]bool{}
	for _, rel := range rels.All() {
		if rel.External() {
			continue
		}
		if name, err := rels.TargetPart(rel); err == nil && opc.PartKey(name) == opc.PartKey(part) {
			ids[rel.ID] = true
		}
	}
	_, x, err := env.Main()
	if err != nil {
		return false, err
	}
	for _, s := range view.SectPrNodes(x) {
		for e := range s.ElementsSeq() {
			if e != ref && (model.IsW(e, headerStory.ref) || model.IsW(e, footerStory.ref)) && ids[model.AttrOr(e, "id")] {
				return true, nil
			}
		}
	}
	return false, nil
}

// onOwnStory runs edit, an operation on section sect's story of c, once
// reference ref names a copy of part that no other section shows.
func (env *Env) onOwnStory(c chrome, sect, ref *tree.Node, part string, edit func() error) error {
	h, err := env.sectionHandle(sect)
	if err != nil {
		return err
	}
	own, err := env.WS.CopyStory(h, ref, part, c.word, c.rel, c.ct)
	if errors.Is(err, docxedit.ErrStoryCopyLimit) {
		return reject("operation_failed", "at", "the copies of headers and footers that sections share would take more than %d MB of memory: split the plan into several", docxedit.StoryCopyLimit>>20)
	}
	if err != nil {
		return err
	}
	if err := edit(); err != nil {
		return err
	}
	return env.WS.Renew(own, env.Index)
}

// storyDeleted reports whether a tracked deletion of the content of story
// root records nothing, the story being empty or deleted already: it
// makes the deletion on a private copy (core.Private).
func (env *Env) storyDeleted(root *tree.Node) bool {
	orig := root.Bytes()
	doc, err := tree.Parse(orig)
	if err != nil || doc.Root() == nil {
		return false
	}
	priv := *env
	priv.Rev = revise.New(env.Author, env.Now, revise.Track)
	if err := priv.trackStory(core.Private(docxedit.Format, doc.Root()), doc.Root().Elements(), nil, nil, nil); err != nil {
		return false
	}
	return bytes.Equal(doc.Root().Bytes(), orig)
}
