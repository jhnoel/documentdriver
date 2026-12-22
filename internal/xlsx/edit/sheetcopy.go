package edit

import (
	"fmt"
	"path"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The sheet copy (sheet.duplicate): a new worksheet part holding the
// caller's copy of a sheet's text, the relationships the copy keeps,
// and the source's sheet-scoped defined names.

// CopyableRel reports whether CopySheet copies relationship r of a
// worksheet: an external hyperlink (kept as it is) or an internal
// printer settings part (the part is copied). Every other relationship
// (tables, drawings, comments, VML, pivot tables, controls, anything
// unknown) is not copied, and the caller refuses the copy.
func CopyableRel(r opc.Relationship) bool {
	switch {
	case ctypes.Is(r.Type, ctypes.RelHyperlink):
		return r.External()
	case ctypes.Is(r.Type, ctypes.RelPrinterSettings):
		return !r.External()
	}
	return false
}

// SheetRels returns the relationships of the worksheet from (its
// relationships part as the plan leaves it), nil for none; an error
// when the part does not parse.
func (w *Workspace) SheetRels(from SheetRef) ([]opc.Relationship, error) {
	rels, err := w.pkg.Rels(from.Part)
	if err != nil {
		return nil, err
	}
	return rels.All(), nil
}

// CopySheet adds a worksheet named name after the last sheet (as
// AddSheet does) holding text, the caller's copy of the worksheet
// from, and gives it a copy of from's relationships part with the same
// ids: an external hyperlink is kept as it is, and a printer settings
// part is copied to a new part beside it (printerSettingsN with the
// first free N and its extension) that the copied relationship targets,
// one copy however many relationships target the part;
// a printer settings relationship whose part is missing is kept as it
// is. A relationship CopyableRel refuses is an error, before anything
// is written. Then ReloadBook; it returns the new entry.
func (w *Workspace) CopySheet(from SheetRef, name, text string) (SheetRef, error) {
	if from.Part == "" {
		return SheetRef{}, fmt.Errorf("%w: sheet %s has no part", ErrNotFound, from.Name)
	}
	rels, err := w.pkg.Rels(from.Part)
	if err != nil {
		return SheetRef{}, err
	}
	byID := map[string]opc.Relationship{}
	for _, r := range rels.All() {
		if !CopyableRel(r) {
			return SheetRef{}, fmt.Errorf("edit: sheet %s: a relationship of type %s is not copied", from.Name, r.Type)
		}
		if _, dup := byID[r.ID]; !dup {
			byID[r.ID] = r
		}
	}
	ref, err := w.addWorksheet(name, []byte(text))
	if err != nil || len(byID) == 0 {
		return ref, err
	}
	pt, err := w.pkg.Part(rels.Name())
	if err != nil {
		return SheetRef{}, err
	}
	b, err := pt.Bytes()
	if err != nil {
		return SheetRef{}, err
	}
	src := string(b)
	var edits []xmlscan.Edit
	copied := map[string]string{} // the target of each part's copy, by part key
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return SheetRef{}, fmt.Errorf("edit: %s: %w", rels.Name(), err)
		}
		i = t.End
		if !t.IsElement() || t.Local(src) != "Relationship" {
			continue
		}
		id, _ := xmlscan.FindAttr(src, t, "Id")
		r, ok := byID[id.Value(src)]
		if !ok || !ctypes.Is(r.Type, ctypes.RelPrinterSettings) {
			continue
		}
		part, err := rels.TargetPart(r)
		if err != nil {
			continue // kept as it is (the defect the input had)
		}
		target, done := copied[opc.PartKey(part)]
		if !done {
			if target, err = w.copyPrinterSettings(rels, r, from.Part, ref.Part); err != nil {
				return SheetRef{}, err
			}
			copied[opc.PartKey(part)] = target
		}
		if target == "" {
			continue
		}
		tag, err := xmlscan.EditTag(src, t, xmlscan.AttrEdit{Name: "Target", Value: target})
		if err != nil {
			return SheetRef{}, err
		}
		edits = append(edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: tag})
	}
	out, err := xmlscan.Apply(src, edits)
	if err != nil {
		return SheetRef{}, err
	}
	if err := w.AddPart(opc.RelsName(ref.Part), []byte(out), ctypes.CTPackageRelationships); err != nil {
		return SheetRef{}, err
	}
	return ref, nil
}

// copyPrinterSettings copies the printer settings part relationship r
// of the sheet part from targets to a new part beside it, and returns
// the target the copy's relationship takes from sheet part to: relative
// as r's when both sheets share a folder, else absolute. It returns ""
// when r's part is missing (the relationship is kept as it is).
func (w *Workspace) copyPrinterSettings(rels *opc.Rels, r opc.Relationship, from, to string) (string, error) {
	// A target that does not resolve to a part is kept as it is (the
	// defect the input had).
	part, terr := rels.TargetPart(r)
	if terr != nil || !w.pkg.Has(part) {
		return "", nil
	}
	pt, err := w.pkg.Part(part)
	if err != nil {
		return "", err
	}
	data, err := pt.Bytes()
	if err != nil {
		return "", err
	}
	dir, ext := path.Dir(part), path.Ext(part)
	n := 1
	for w.pkg.Has(dir + "/printerSettings" + strconv.Itoa(n) + ext) {
		n++
	}
	name := dir + "/printerSettings" + strconv.Itoa(n) + ext
	if err := w.AddPart(name, data, ctypes.CTSpreadsheetmlPrinterSettings); err != nil {
		return "", err
	}
	target := r.Target
	if i := strings.IndexAny(target, "#?"); i >= 0 {
		target = target[:i]
	}
	if strings.HasPrefix(target, "/") || path.Dir(from) != path.Dir(to) {
		return name, nil
	}
	return path.Join(path.Dir(target), path.Base(name)), nil
}

// NameCopy is one definedName CopyDefinedNames copies: the Index-th
// definedName in document order (DefinedNames' order), given Text as
// its formula.
type NameCopy struct {
	Index int
	Text  string
}

// CopyDefinedNames appends, in the order of copies, a copy of each
// named definedName scoped to sheet, with its Text as the formula:
// every attribute but localSheetId is kept as stored, in its order. A
// name already in that scope (ignoring case, as strings.EqualFold, so
// one copied earlier counts) is an error; so is an index past the last
// definedName; a scope sheet the workbook does not have is
// ErrNotFound. It reads the names once, so its cost is linear in the
// names, not in the names times the copies.
func (w *Workspace) CopyDefinedNames(sheet string, copies []NameCopy) error {
	if len(copies) == 0 {
		return nil
	}
	ref, ok := w.SheetRef(sheet)
	if !ok {
		return fmt.Errorf("%w: sheet %s", ErrNotFound, sheet)
	}
	root, err := w.namesRoot()
	if err != nil {
		return err
	}
	c := sml.MainChild(root, "definedNames")
	if c == nil {
		return fmt.Errorf("edit: no definedName %d", copies[0].Index)
	}
	// One pass: the elements by index, and the names already in the
	// scope, keyed by their simple case fold (equal exactly when
	// strings.EqualFold is, as findName compares). The scope of an
	// entry is the sheet at its localSheetId; sheet names are unique
	// ignoring case, so that is ref.Index.
	var els []*tree.Node
	taken := map[string]bool{}
	entries := sml.DefinedNames(c, len(w.sheets))
	for e := range c.ElementsSeq() {
		if !e.Is(c.Space(), "definedName") {
			continue
		}
		if n := entries[len(els)]; n.Local == ref.Index {
			taken[casefold.Simple(n.Name)] = true
		}
		els = append(els, e)
	}
	frags := make([]string, len(copies))
	for k, cp := range copies {
		if cp.Index < 0 || cp.Index >= len(els) {
			return fmt.Errorf("edit: no definedName %d", cp.Index)
		}
		e := els[cp.Index]
		name, _ := e.Attr("name")
		key := casefold.Simple(name)
		if taken[key] {
			return fmt.Errorf("edit: the name %s exists in sheet %s", name, ref.Name)
		}
		taken[key] = true
		var wr splice.Writer
		wr.Start("definedName")
		for q, v := range e.AttrsSeq() {
			switch {
			case q == "xmlns" || strings.HasPrefix(q, "xmlns:"):
			case q == "localSheetId":
				wr.Attr(q, strconv.Itoa(ref.Index))
			default:
				wr.Attr(q, v)
			}
		}
		wr.Text(cp.Text)
		wr.End()
		if frags[k], err = wr.String(); err != nil {
			return err
		}
	}
	if _, err := w.WorkbookHandle(); err != nil {
		return err
	}
	return w.insertSmallEach(w.wb, c, "x:CT_DefinedNames", "definedName", frags)
}
