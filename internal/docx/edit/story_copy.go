package edit

import (
	"bytes"
	"errors"
	"path"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// StoryCopy is a header or footer part CopyStory copied: the copy, and
// the identities it holds in common with the part it was copied from
// until Renew.
type StoryCopy struct {
	Part      string // the copy
	paras     map[string]bool
	revisions map[string]bool
	bookmarks map[string]bool
}

// StoryCopyLimit bounds what the story parts one plan copies (CopyStory)
// take, as storyCost counts it. Each copy is a parsed part of its own until the plan is
// done, and the sections that share a part can be many: without a bound a
// small document and a short plan need any amount of memory.
const StoryCopyLimit = 64 << 20

// storyCost is what a copy of the story part data counts against
// StoryCopyLimit: its bytes, and 256 for each tag, because a part of many
// small elements takes far more memory parsed than its bytes say.
func storyCost(data []byte) int {
	return len(data) + 256*bytes.Count(data, []byte("<"))
}

// ErrStoryCopyLimit is CopyStory's error for a copy past StoryCopyLimit;
// nothing is copied.
var ErrStoryCopyLimit = errors.New("edit: the plan's copies of shared headers and footers pass the limit")

// CopyStory gives reference ref (a w:headerReference or
// w:footerReference, changed through h) a part of its own: a copy of
// story part part, beside it, named after stem (header, footer), of
// relationship type rel and content type ct, with the bytes part has
// now and the same relationships under the same ids. The parts those
// name (a picture) stay shared. The copy keeps the paragraph ids,
// revision ids and bookmarks of part, so that what read shows of part
// can still be edited in it; Renew parts them. A copy that would take
// the plan's copies past StoryCopyLimit is ErrStoryCopyLimit.
func (w *Workspace) CopyStory(h *core.Handle, ref *tree.Node, part, stem, rel, ct string) (*StoryCopy, error) {
	doc, err := w.Tree(part)
	if err != nil {
		return nil, err
	}
	data := doc.Bytes()
	cost := storyCost(data)
	if cost > StoryCopyLimit-w.copied {
		return nil, ErrStoryCopyLimit
	}
	w.copied += cost
	var related []byte
	if name := opc.RelsName(part); w.pkg.Has(name) {
		pt, err := w.pkg.Part(name)
		if err != nil {
			return nil, err
		}
		if related, err = pt.Bytes(); err != nil {
			return nil, err
		}
	}
	c := &StoryCopy{
		Part:  w.PartName(path.Dir(part), stem, ".xml"),
		paras: map[string]bool{}, revisions: map[string]bool{}, bookmarks: map[string]bool{},
	}
	rid, err := w.AddPartFrom(w.doc, rel, ct, c.Part, data)
	if err != nil {
		return nil, err
	}
	if related != nil {
		name := opc.RelsName(c.Part)
		w.core.DeclarePart(name)
		if _, err := w.pkg.AddPart(name, related, ctypes.CTPackageRelationships); err != nil {
			return nil, err
		}
	}
	own, err := w.Tree(c.Part)
	if err != nil {
		return nil, err
	}
	if own.Root() != nil && doc.Root() != nil {
		w.core.RecordCopy(own.Root(), doc.Root())
	}
	own.Node().Walk(func(n *tree.Node) bool {
		switch {
		case model.IsW(n, "p"):
			c.paras[storedParaID(n)] = true
		case isRevision(n, true):
			c.revisions[model.AttrOr(n, "id")] = true
		case model.IsW(n, "bookmarkStart"):
			c.bookmarks[model.AttrOr(n, "id")] = true
		}
		return true
	})
	return c, h.SetNodeAttr(ref, idAttr(ref), rid)
}

// Renew makes what the copy still has of the original's identities its
// own, once the operation (its index op) has edited it: each paragraph
// id and revision id it shares gets a fresh one, the same for every
// element that held it (the two halves of a range, the two forms of
// alternate content), and a bookmark it shares goes, as a bookmark's
// name is one place in the document: the original's.
func (w *Workspace) Renew(c *StoryCopy, op int) error {
	doc, err := w.Tree(c.Part)
	if err != nil {
		return err
	}
	h, err := w.core.Part(c.Part)
	if err != nil {
		return err
	}
	var paras, revisions, bookmarks []*tree.Node
	var old []string // the shared paragraph ids left, in document order
	paraIDs, revisionIDs := map[string]string{}, map[string]string{}
	doc.Node().Walk(func(n *tree.Node) bool {
		switch {
		case model.IsW(n, "p"):
			id := storedParaID(n)
			if _, valid := model.ParaIDValue(id); !valid || !c.paras[id] {
				break
			}
			if _, seen := paraIDs[id]; !seen {
				paraIDs[id] = ""
				old = append(old, id)
			}
			paras = append(paras, n)
		case isRevision(n, true):
			if idAttr(n) != "" && c.revisions[model.AttrOr(n, "id")] {
				revisions = append(revisions, n)
			}
		case model.IsW(n, "bookmarkStart"), model.IsW(n, "bookmarkEnd"):
			if c.bookmarks[model.AttrOr(n, "id")] {
				bookmarks = append(bookmarks, n)
			}
		}
		return true
	})
	if len(old) > 0 {
		fresh, err := w.ParaIDs(c.Part, op, 0, len(old))
		if err != nil {
			return err
		}
		for i, id := range old {
			paraIDs[id] = fresh[i]
		}
	}
	for _, p := range paras {
		if err := h.SetNodeAttr(p, paraIDAttr(p), paraIDs[storedParaID(p)]); err != nil {
			return err
		}
	}
	for _, n := range revisions {
		id := model.AttrOr(n, "id")
		if revisionIDs[id] == "" {
			if revisionIDs[id], err = w.RevisionID(c.Part); err != nil {
				return err
			}
		}
		if err := h.SetNodeAttr(n, idAttr(n), revisionIDs[id]); err != nil {
			return err
		}
	}
	for _, n := range bookmarks {
		if err := h.RemoveNode(n); err != nil {
			return err
		}
	}
	return nil
}
