package edit

import (
	"fmt"
	"path"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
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
// first free N and its extension) that the copied relationship targets;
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
		target, err := w.copyPrinterSettings(rels, r, from.Part, ref.Part)
		if err != nil {
			return SheetRef{}, err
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

// CopyDefinedName appends a copy of the i-th definedName in document
// order (DefinedNames' order) scoped to sheet, with text as its
// formula: every attribute but localSheetId is kept as stored, in its
// order. A name already in that scope (ignoring case) is an error; a
// scope sheet the workbook does not have is ErrNotFound.
func (w *Workspace) CopyDefinedName(i int, sheet, text string) error {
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
		return fmt.Errorf("edit: no definedName %d", i)
	}
	k := 0
	for e := range c.ElementsSeq() {
		if !e.Is(c.Space(), "definedName") {
			continue
		}
		if k < i {
			k++
			continue
		}
		name, _ := e.Attr("name")
		if dup, err := w.findName(name, ref.Name); err != nil || dup != nil {
			if err == nil {
				err = fmt.Errorf("edit: the name %s exists in sheet %s", name, ref.Name)
			}
			return err
		}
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
		wr.Text(text)
		wr.End()
		frag, err := wr.String()
		if err != nil {
			return err
		}
		if _, err := w.WorkbookHandle(); err != nil {
			return err
		}
		return w.insertSmall(w.wb, c, "x:CT_DefinedNames", "definedName", frag)
	}
	return fmt.Errorf("edit: no definedName %d", i)
}
