package edit

import (
	"errors"
	"fmt"
	"path"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/emit"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// AddPage adds a page: its entry (emit.PageXML) in pages.xml after the
// page after (appended when ""), its part (emit.PageContentsXML) at the
// next free visio/pages/page<n>.xml with one Override and one
// relationship. It returns the page's address. Chunk E2.
func (w *Workspace) AddPage(entry func(relID string) ([]byte, error), after string) (string, error) {
	if entry == nil {
		return "", errors.New("vsdx edit: a page entry function is required")
	}
	if w.pagesPart == "" {
		return "", fmt.Errorf("%w: %s", ErrNotFound, "pages")
	}
	if err := w.pkg.RegistersTypes(); err != nil {
		return "", fmt.Errorf("vsdx edit: %w", err)
	}
	var afterAddr vsd.Address
	hasAfter := after != ""
	if hasAfter {
		a, err := vsd.Parse(after)
		if err != nil {
			return "", fmt.Errorf("vsdx edit: %w", err)
		}
		if a.Kind != vsd.KindPage || a.InMaster {
			return "", fmt.Errorf("vsdx edit: %s: want a page address (page0)", after)
		}
		afterAddr = a
	}
	root, err := w.pagesRoot("pages")
	if err != nil {
		return "", err
	}
	var largest uint32
	seenAny := false
	var afterNode *tree.Node
	afterSeen := 0
	for p := range root.ElementsSeq() {
		if !isElem(p, vsd.ElemPage) {
			continue
		}
		pid, ok := shapeID(p)
		if !ok {
			continue
		}
		if !seenAny || pid > largest {
			largest, seenAny = pid, true
		}
		for _, attr := range [...]string{"BackPage", "AssociatedPage"} {
			if other, ok := connectID(p, attr); ok && other != noID {
				largest = max(largest, other)
			}
		}
		if hasAfter && pid == afterAddr.Container {
			afterSeen++
			if afterSeen == afterAddr.PageDup {
				afterNode = p
			}
		}
	}
	if hasAfter && afterNode == nil {
		return "", fmt.Errorf("%w: %s", ErrNotFound, after)
	}
	var nextID uint32
	if seenAny {
		if largest == ^uint32(0) {
			return "", errors.New("vsdx edit: page ID space exhausted")
		}
		nextID = largest + 1
	}
	// Nor does a new page take an ID something still names: a comment
	// or a window left of a page that is gone.
	if named, ok := w.highestPageNamed(); ok && named >= nextID {
		nextID = named + 1
	}
	rels, err := w.pkg.Rels(w.pagesPart)
	if err != nil {
		// The new page's relationship cannot be added to a
		// relationships part that cannot be read (§10).
		return "", &Unreadable{Target: "pages", Detail: err.Error()}
	}
	relID := rels.NextID()
	partName := nextPagePart(w.pkg, path.Dir(w.pagesPart))
	frag, err := entry(relID)
	if err != nil {
		return "", fmt.Errorf("vsdx edit: page entry: %w", err)
	}
	nodes, err := w.core.Parse(root, frag, nil)
	if err != nil {
		return "", fmt.Errorf("vsdx edit: page entry: %w", err)
	}
	if len(nodes) != 1 || nodes[0].Kind() != tree.ElementNode || !isElem(nodes[0], vsd.ElemPage) {
		return "", errors.New("vsdx edit: page entry is not a single Page element")
	}
	pageNode := nodes[0]
	relElem := child(pageNode, vsd.ElemRel)
	if relElem == nil {
		return "", errors.New("vsdx edit: page entry has no Rel")
	}
	gotRel, ok := relElem.AttrNS(vsd.NSRel, "id")
	if !ok || gotRel != relID {
		return "", fmt.Errorf("vsdx edit: page entry relates %q, want %q", gotRel, relID)
	}
	var pos core.Position
	if hasAfter {
		pos = core.After(afterNode, nil)
	} else {
		pos, err = w.core.SlotEnd(root, "v:Pages", vsdxNS.Name(vsd.ElemPage), true, nil, nil)
		if err != nil {
			return "", err
		}
	}
	name, _ := pageNode.Attr("Name")
	nameU, _ := pageNode.Attr("NameU")
	if err := w.AddPart(partName, emit.PageContentsXML(), ctypes.CTMsVisioPage); err != nil {
		return "", err
	}
	gotID, err := w.AddRel(w.pagesPart, ctypes.RelPage, path.Base(partName))
	if err != nil {
		return "", err
	}
	if gotID != relID {
		return "", fmt.Errorf("vsdx edit: relationship %q, want %q", gotID, relID)
	}
	if err := w.core.Insert(w.pagesPart, pos, pageNode, []core.NodeAttr{{Node: pageNode, Name: "ID", Value: strconv.FormatUint(uint64(nextID), 10)}}); err != nil {
		return "", err
	}
	w.doc.Pages = append(w.doc.Pages, doc.PageEntry{ID: nextID, Name: name, NameU: nameU, PageSheet: child(pageNode, vsd.ElemPageSheet), Part: partName})
	return vsd.PageID(nextID, 1), nil
}

// RenamePage sets a page's Name and NameU, and rewrites what names the
// page by its name (renameRefs); a name another page has (ignoring case)
// is refused. It returns the addresses of the shapes and pages that were
// rewritten. Chunk E2.
func (w *Workspace) RenamePage(page, name string) ([]string, error) {
	if name == "" {
		return nil, errors.New("vsdx edit: a page name cannot be empty")
	}
	a, err := vsd.Parse(page)
	if err != nil {
		return nil, fmt.Errorf("vsdx edit: %w", err)
	}
	if a.Kind != vsd.KindPage || a.InMaster {
		return nil, fmt.Errorf("vsdx edit: %s: want a page address (page0)", page)
	}
	if w.pagesPart == "" {
		return nil, fmt.Errorf("%w: %s", ErrNotFound, page)
	}
	root, err := w.pagesRoot(page)
	if err != nil {
		return nil, err
	}
	target := findPageElem(root, a.Container, a.PageDup)
	if target == nil {
		return nil, fmt.Errorf("%w: %s", ErrNotFound, page)
	}
	for p := range root.ElementsSeq() {
		if !isElem(p, vsd.ElemPage) || p == target {
			continue
		}
		if n, _ := p.Attr("Name"); ascii.EqualFold(n, name) {
			return nil, fmt.Errorf("vsdx edit: page name %q is already used", name)
		}
		if n, _ := p.Attr("NameU"); ascii.EqualFold(n, name) {
			return nil, fmt.Errorf("vsdx edit: page name %q is already used", name)
		}
	}
	at, seen := -1, 0
	for i := range w.doc.Pages {
		if w.doc.Pages[i].ID != a.Container {
			continue
		}
		if seen++; seen == a.PageDup {
			at = i
			break
		}
	}
	var changed []string
	if at >= 0 {
		if changed, err = w.renameRefs(at, name); err != nil {
			return nil, err
		}
	}
	h := w.core.Target(w.pagesPart, page, []*tree.Node{target})
	if err := h.SetAttr(core.Path{}, "NameU", name); err != nil {
		return nil, err
	}
	if err := h.SetAttr(core.Path{}, "Name", name); err != nil {
		return nil, err
	}
	if at >= 0 {
		w.doc.Pages[at].Name, w.doc.Pages[at].NameU = name, name
	}
	return changed, nil
}

// findPageElem returns the dup-th Page with stored ID id in root (the
// root's Page children, in stored order), or nil.
func findPageElem(root *tree.Node, id uint32, dup int) *tree.Node {
	seen := 0
	for p := range root.ElementsSeq() {
		if !isElem(p, vsd.ElemPage) {
			continue
		}
		pid, ok := shapeID(p)
		if !ok || pid != id {
			continue
		}
		seen++
		if seen == dup {
			return p
		}
	}
	return nil
}

// pagesRoot returns the root of the pages.xml working tree, reporting
// target unreadable when the part is missing, malformed or not a Pages
// part.
func (w *Workspace) pagesRoot(target string) (*tree.Node, error) {
	d, err := w.core.Tree(w.pagesPart)
	if err != nil {
		return nil, &Unreadable{Target: target, Detail: err.Error()}
	}
	root := d.Root()
	if !isElem(root, vsd.ElemPages) {
		return nil, &Unreadable{Target: target, Detail: "it is not a " + vsd.ElemPages + " part"}
	}
	return root, nil
}

// nextPagePart returns the next free part name dir/page<n>.xml (n from
// 1) that the package does not hold and did not hold when it was opened:
// a new page is a new part, never a replacement of a deleted page's part.
func nextPagePart(pkg *opc.Package, dir string) string {
	for n := 1; ; n++ {
		cand := path.Join(dir, fmt.Sprintf("page%d.xml", n))
		if !pkg.Has(cand) && !pkg.InInput(cand) {
			return cand
		}
	}
}

// SetPageBackground sets the Background and BackPage attributes of
// the Page element of page (docs/contract.md §3, Background pages):
// background, when not nil, writes Background='1' or removes it;
// clearBack removes BackPage; back, when not nil, writes BackPage as
// that page ID. The document's page entries follow.
func (w *Workspace) SetPageBackground(page string, background *bool, back *uint32, clearBack bool) error {
	a, err := vsd.Parse(page)
	if err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	if a.Kind != vsd.KindPage || a.InMaster || w.pagesPart == "" {
		return fmt.Errorf("%w: %s", ErrNotFound, page)
	}
	root, err := w.pagesRoot(page)
	if err != nil {
		return err
	}
	target := findPageElem(root, a.Container, a.PageDup)
	if target == nil {
		return fmt.Errorf("%w: %s", ErrNotFound, page)
	}
	h := w.core.Target(w.pagesPart, page, []*tree.Node{target})
	if background != nil {
		if *background {
			if err := h.SetAttr(core.Path{}, "Background", "1"); err != nil {
				return err
			}
		} else if err := h.RemoveAttr(core.Path{}, "Background"); err != nil {
			return err
		}
	}
	if clearBack {
		if err := h.RemoveAttr(core.Path{}, "BackPage"); err != nil {
			return err
		}
	}
	if back != nil {
		if err := h.SetAttr(core.Path{}, "BackPage", strconv.FormatUint(uint64(*back), 10)); err != nil {
			return err
		}
	}
	seen := 0
	for i := range w.doc.Pages {
		if w.doc.Pages[i].ID != a.Container {
			continue
		}
		seen++
		if seen != a.PageDup {
			continue
		}
		e := &w.doc.Pages[i]
		if background != nil {
			e.Background = *background
		}
		if clearBack {
			e.BackPage, e.HasBack = 0, false
		}
		if back != nil {
			e.BackPage, e.HasBack = *back, true
		}
		break
	}
	return nil
}

// PagesRoot returns the Pages element of the working pages part, for
// callers that read page attributes without opening the document.
func (w *Workspace) PagesRoot() (*tree.Node, error) {
	if w.pagesPart == "" {
		return nil, ErrNotFound
	}
	return w.pagesRoot("pages")
}
