package edit

import (
	"fmt"
	"path"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The workbook-level edits (designer-owned shell): defined names, sheet
// entries, and whole small parts the shift writes back. The ops' glue
// calls these; the kernels never do.

// DefinedName is one <definedName> as stored.
type DefinedName struct {
	// Name is @name; Sheet the scope sheet's name ("" for workbook scope,
	// and for a localSheetId that names no sheet: LocalID then says
	// which); Text the stored formula; Hidden @hidden.
	Name, Sheet, Text string
	LocalID           int // -1 when absent
	Hidden            bool
}

// namesRoot returns the workbook tree's root, or its load error.
func (w *Workspace) namesRoot() (*tree.Node, error) {
	doc, err := w.WorkbookTree()
	if err != nil {
		return nil, err
	}
	return doc.Root(), nil
}

// DefinedNames returns the workbook's defined names in document order.
func (w *Workspace) DefinedNames() ([]DefinedName, error) {
	root, err := w.namesRoot()
	if err != nil {
		return nil, err
	}
	var out []DefinedName
	if c := sml.MainChild(root, "definedNames"); c != nil {
		for _, n := range sml.DefinedNames(c, len(w.sheets)) {
			d := DefinedName{Name: n.Name, Text: n.Text, LocalID: n.Local, Hidden: n.Hidden}
			if n.Local >= 0 {
				d.Sheet = w.sheets[n.Local].Name
			}
			out = append(out, d)
		}
	}
	return out, nil
}

// findName returns the definedName element named name in scope sheet
// ("" for workbook scope), ignoring case. A name whose localSheetId is
// invalid (LocalID -2) is in no scope: it matches neither a sheet nor
// the workbook.
func (w *Workspace) findName(name, sheet string) (*tree.Node, error) {
	root, err := w.namesRoot()
	if err != nil {
		return nil, err
	}
	c := sml.MainChild(root, "definedNames")
	if c == nil {
		return nil, nil
	}
	entries := sml.DefinedNames(c, len(w.sheets))
	k := -1
	for i, n := range entries {
		scope := ""
		if n.Local >= 0 {
			scope = w.sheets[n.Local].Name
		}
		if strings.EqualFold(n.Name, name) && strings.EqualFold(scope, sheet) && (sheet != "" || n.Local == -1) {
			k = i
			break
		}
	}
	if k < 0 {
		return nil, nil
	}
	// The k-th entry is the k-th definedName child in the namespace
	// sml.DefinedNames counts, so the same count finds its element.
	for e := range c.ElementsSeq() {
		if !e.Is(c.Space(), "definedName") {
			continue
		}
		if k == 0 {
			return e, nil
		}
		k--
	}
	return nil, nil
}

// AddDefinedName appends <definedName name localSheetId?>text</definedName>
// to definedNames (made in x:CT_Workbook order when missing). A name
// already in that scope (ignoring case) is an error (the op refuses
// first); a scope sheet the workbook does not have is ErrNotFound.
func (w *Workspace) AddDefinedName(name, sheet, text string) error {
	return w.addDefinedName(name, sheet, text, false)
}

// addDefinedName is AddDefinedName, with hidden="1" written after the
// scope when hidden is set (the attribute order Excel writes).
func (w *Workspace) addDefinedName(name, sheet, text string, hidden bool) error {
	if e, err := w.findName(name, sheet); err != nil || e != nil {
		if err == nil {
			err = fmt.Errorf("edit: the name %s exists", name)
		}
		return err
	}
	var wr splice.Writer
	wr.Start("definedName")
	wr.Attr("name", name)
	if sheet != "" {
		ref, ok := w.SheetRef(sheet)
		if !ok {
			return fmt.Errorf("%w: sheet %s", ErrNotFound, sheet)
		}
		wr.Attr("localSheetId", strconv.Itoa(ref.Index))
	}
	if hidden {
		wr.Attr("hidden", "1")
	}
	wr.Text(text)
	wr.End()
	frag, err := wr.String()
	if err != nil {
		return err
	}
	if _, err := w.WorkbookHandle(); err != nil {
		return err
	}
	root, err := w.namesRoot()
	if err != nil {
		return err
	}
	c := sml.MainChild(root, "definedNames")
	if c == nil {
		if err := w.insertSmall(w.wb, root, "x:CT_Workbook", "definedNames", "<definedNames>"+frag+"</definedNames>"); err != nil {
			return err
		}
		return nil
	}
	return w.insertSmall(w.wb, c, "x:CT_DefinedNames", "definedName", frag)
}

// SetDefinedName replaces the stored formula of the name (keeping its
// attributes); ErrNotFound when there is none.
func (w *Workspace) SetDefinedName(name, sheet, text string) error {
	e, err := w.findName(name, sheet)
	if err != nil {
		return err
	}
	if e == nil {
		return fmt.Errorf("%w: name %s", ErrNotFound, name)
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return err
	}
	return h.SetText(e, text)
}

// DeleteDefinedName removes the name, and definedNames when it empties
// (survey R7); ErrNotFound when there is none.
func (w *Workspace) DeleteDefinedName(name, sheet string) error {
	e, err := w.findName(name, sheet)
	if err != nil {
		return err
	}
	if e == nil {
		return fmt.Errorf("%w: name %s", ErrNotFound, name)
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return err
	}
	parent := e.Parent()
	if err := h.RemoveNode(e); err != nil {
		return err
	}
	if !parent.HasElements() {
		return h.RemoveNode(parent)
	}
	return nil
}

// NameText is a new stored formula for the Index-th definedName in
// document order.
type NameText struct {
	Index int
	Text  string
}

// SetDefinedNameTexts rewrites the stored formula of each named
// definedName (the structural shift's write-back of shift.DefinedName,
// and sheet.rename's and sheet.delete's), in one walk of the names and with one workbook handle,
// so its cost is linear in the names, not in the names times the
// edits; edits are in ascending Index order. An edit whose text the
// name already has changes nothing; an index that is not ascending or
// past the last definedName is an error.
func (w *Workspace) SetDefinedNameTexts(edits []NameText) error {
	if len(edits) == 0 {
		return nil
	}
	root, err := w.namesRoot()
	if err != nil {
		return err
	}
	c := sml.MainChild(root, "definedNames")
	j, k := 0, 0
	var h *core.Handle
	if c != nil {
		for e := range c.ElementsSeq() {
			if j == len(edits) {
				break
			}
			if !e.Is(c.Space(), "definedName") {
				continue
			}
			if edits[j].Index < k {
				return fmt.Errorf("edit: definedName %d out of order", edits[j].Index)
			}
			if k == edits[j].Index {
				if text := edits[j].Text; e.Text() != text {
					if h == nil {
						if h, err = w.WorkbookHandle(); err != nil {
							return err
						}
					}
					if err := h.SetText(e, text); err != nil {
						return err
					}
				}
				j++
			}
			k++
		}
	}
	if j < len(edits) {
		return fmt.Errorf("edit: no definedName %d", edits[j].Index)
	}
	return nil
}

// AddSheet adds an empty worksheet named name after the last sheet: the
// part worksheets/sheetN.xml beside the workbook part
// (/xl/worksheets/sheetN.xml for /xl/workbook.xml; the first free N) holding
// BlankWorksheet in the workbook's namespace, its content-type override,
// a workbook relationship and a <sheet> entry (sheetId the largest plus
// one), then ReloadBook. The caller checks the name.
func (w *Workspace) AddSheet(name string) (SheetRef, error) {
	root, err := w.namesRoot()
	if err != nil {
		return SheetRef{}, err
	}
	return w.addWorksheet(name, []byte(BlankWorksheet(root.Space())))
}

// addWorksheet adds the worksheet part /xl/worksheets/sheetN.xml (the
// first free N) holding data, its content-type override, a workbook
// relationship and a <sheet> entry named name after the last one
// (sheetId the largest plus one), then ReloadBook. It returns the new
// entry.
func (w *Workspace) addWorksheet(name string, data []byte) (SheetRef, error) {
	// Beside the workbook part, wherever the package keeps it, so that
	// the relationship's relative target names the part added.
	dir := path.Dir(w.wb)
	n := 1
	for w.pkg.Has(path.Join(dir, "worksheets", "sheet"+strconv.Itoa(n)+".xml")) {
		n++
	}
	part := path.Join(dir, "worksheets", "sheet"+strconv.Itoa(n)+".xml")
	if err := w.AddPart(part, data, ctypes.CTSpreadsheetmlWorksheet); err != nil {
		return SheetRef{}, err
	}
	return w.addSheetEntry(name, part)
}

// addSheetEntry adds a workbook relationship (worksheetRelType) to the
// worksheet part
// and a <sheet> entry named name for it after the last one (sheetId the
// largest plus one), then ReloadBook. The relationship's target is
// relative to the workbook's folder when the part is under it (as
// Excel writes worksheets/sheetN.xml), else absolute.
func (w *Workspace) addSheetEntry(name, part string) (SheetRef, error) {
	target := part
	if rel, ok := strings.CutPrefix(part, path.Dir(w.wb)+"/"); ok {
		target = rel
	}
	rels, err := w.pkg.Rels(w.wb)
	if err != nil {
		return SheetRef{}, err
	}
	w.core.DeclarePart(rels.Name())
	rid, err := rels.Add(w.worksheetRelType(rels), target, false)
	if err != nil {
		return SheetRef{}, err
	}
	id := 0
	for _, s := range w.sheets {
		id = max(id, s.ID)
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return SheetRef{}, err
	}
	sheets := sml.MainChild(h.Elem(0), "sheets")
	if sheets == nil {
		return SheetRef{}, fmt.Errorf("edit: the workbook has no sheets element")
	}
	var wr splice.Writer
	wr.Start("sheet")
	wr.Attr("name", name)
	wr.Attr("sheetId", strconv.Itoa(id+1))
	if rp, relNS := relPrefix(sheets); rp != "" {
		wr.Attr(rp+":id", rid)
	} else {
		// The workbook declares the namespace only on each entry, as
		// some writers do: the new entry declares it the same way.
		wr.Attr("r:id", rid)
		wr.Attr("xmlns:r", relNS)
	}
	wr.End()
	frag, err := wr.String()
	if err != nil {
		return SheetRef{}, err
	}
	if err := w.insertSmall(w.wb, sheets, "x:CT_Sheets", "sheet", frag); err != nil {
		return SheetRef{}, err
	}
	if err := w.ReloadBook(); err != nil {
		return SheetRef{}, err
	}
	ref, _ := w.SheetRef(name)
	return ref, nil
}

// worksheetRelType returns the type of a new worksheet's relationship in
// rels, the workbook's: ctypes.RelWorksheet, and in a Strict workbook
// that type in the vocabulary of the first sheet's relationship
// (ctypes.Rebase).
func (w *Workspace) worksheetRelType(rels *opc.Rels) string {
	doc, err := w.WorkbookTree()
	if err != nil || doc.Root().Space() != sml.NSStrict {
		return ctypes.RelWorksheet
	}
	for _, s := range w.sheets {
		if r, ok := rels.Get(s.RID); ok && s.Kind != KindMissing {
			if t, ok := ctypes.Rebase(r.Type, ctypes.RelWorksheet); ok {
				return t
			}
		}
	}
	return ctypes.RelWorksheet
}

// relPrefix returns the prefix bound at n to a relationships namespace
// (Transitional, then Strict) and that namespace; "" and the namespace
// matching n's own (Strict's for a Strict workbook) when none is bound.
func relPrefix(n *tree.Node) (prefix, ns string) {
	for _, u := range []string{sml.NSRel, sml.NSRelStrict} {
		if p, ok := n.LookupNamespace(u); ok && p != "" {
			return p, u
		}
	}
	if n.Space() == sml.NSStrict {
		return "", sml.NSRelStrict
	}
	return "", sml.NSRel
}

// BlankWorksheet is the worksheet sheet.add writes, in namespace ns.
func BlankWorksheet(ns string) string {
	return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
		`<worksheet xmlns="` + ns + `"><dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"/></sheetViews>` +
		`<sheetFormatPr defaultRowHeight="15"/><sheetData/>` +
		`<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/></worksheet>`
}

// RenameSheet sets the sheet entry's name (the caller checks it and
// rewrites the references), then ReloadBook.
func (w *Workspace) RenameSheet(old, name string) error {
	ref, ok := w.SheetRef(old)
	if !ok {
		return fmt.Errorf("%w: sheet %s", ErrNotFound, old)
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return err
	}
	sheets := sml.MainChild(h.Elem(0), "sheets")
	i := 0
	for e := range sheets.ElementsSeq() {
		if !e.Is(sheets.Space(), "sheet") {
			continue
		}
		if i == ref.Index {
			// The input's name back is the input's bytes (R2(b)).
			set := func() error { return h.SetNodeAttr(e, "name", name) }
			if was, ok := h.OriginalAttr(e, "name"); ok && was == name {
				set = func() error { return h.RestoreAttr(e, "name") }
			}
			if err := set(); err != nil {
				return err
			}
			return w.ReloadBook()
		}
		i++
	}
	return fmt.Errorf("edit: sheet entry %d is gone", ref.Index)
}

// PartText returns a small part's current bytes as text, for kernels
// that read it (drawings, comments, pivot caches, tables); "" and no
// error for a part the package does not have.
func (w *Workspace) PartText(part string) (string, error) {
	if !w.pkg.Has(part) {
		return "", nil
	}
	if w.big[opc.PartKey(part)] {
		return "", fmt.Errorf("edit: %s is read through Sheet", part)
	}
	pt, err := w.pkg.Part(part)
	if err != nil {
		return "", err
	}
	b, err := pt.Bytes()
	return string(b), err
}

// SetPartText replaces a small part that no tree edit of this plan has
// touched (a table part, rewritten by shift.Table) with text, declared
// as a whole. Text equal to the current bytes changes nothing.
func (w *Workspace) SetPartText(part, text string) error {
	if w.big[opc.PartKey(part)] || opc.PartKey(part) == opc.PartKey(w.wb) {
		return fmt.Errorf("edit: %s is not replaced whole", part)
	}
	cur, err := w.PartText(part)
	if err != nil || cur == text {
		return err
	}
	if err := tree.Check([]byte(text)); err != nil {
		return fmt.Errorf("edit: %s: %w", part, err)
	}
	pt, err := w.pkg.Part(part)
	if err != nil {
		return err
	}
	w.core.DeclarePart(part)
	pt.SetBytes([]byte(text))
	return nil
}
