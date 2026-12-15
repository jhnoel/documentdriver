package edit

import (
	"errors"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// References to dxfs entries (ruling C13). A plan's new dxfs entry must
// not land on an index a reference the workbook already holds names: a
// conditional format, table or table style whose dxfId is past the end
// of the list would take the plan's format, its bytes the same and its
// meaning not. WithDxf asks dxfNamedAt before every append; the first
// one of a plan scans the workbook once (dxfScanFrom), and a hit is
// checked again against the workbook as the plan has left it, so a
// reference the plan removed no longer blocks.

// dxfRootRel returns the SpreadsheetML root element of the parts a
// workbook reaches through a relationship of type rel that can hold an
// ST_DxfId attribute (the schema's roots whose content reaches one:
// TestDxfAttrsFromSchema), and false for every other type. A macro
// sheet is a worksheet.
func dxfRootRel(rel string) (string, bool) {
	for _, k := range []struct{ rel, root string }{
		{ctypes.RelWorksheet, "worksheet"},
		{ctypes.RelXlMacrosheet, "worksheet"},
		{ctypes.RelDialogsheet, "dialogsheet"},
		{ctypes.RelTable, "table"},
		{ctypes.RelPivotTable, "pivotTableDefinition"},
		{ctypes.RelQueryTable, "queryTable"},
		{ctypes.RelStyles, "styleSheet"},
	} {
		if ctypes.Is(rel, k.rel) {
			return k.root, true
		}
	}
	return "", false
}

// DxfRef is one ST_DxfId attribute in a part.
type DxfRef struct {
	// Part is the part's name; Element and Attr the element's and the
	// attribute's local names; Value the attribute's value as stored
	// (decoded).
	Part, Element, Attr, Value string
	// Sqref is a cfRule's conditionalFormatting sqref as stored, "" for
	// another element.
	Sqref string
}

// What names what holds the reference, in plan terms: "a conditional
// format", "a table", "a table style", "a sort", "a filter" or "a pivot
// table".
func (r DxfRef) What() string {
	switch r.Element {
	case "cfRule":
		return "a conditional format"
	case "table", "tableColumn":
		return "a table"
	case "tableStyleElement":
		return "a table style"
	case "sortCondition":
		return "a sort"
	case "colorFilter":
		return "a filter"
	}
	return "a pivot table"
}

// dxfScan is the tree.Scan visitor of scanDxfRefs: it reports every
// ST_DxfId attribute of an element in a SpreadsheetML main namespace
// (Transitional or Strict), with the sqref of the conditionalFormatting
// it is in.
type dxfScan struct {
	ns    tree.NSStack
	part  string
	sqref string
	refs  []DxfRef
}

// Start records the element's ST_DxfId attributes.
func (v *dxfScan) Start(n *tree.Node) error {
	v.ns.Push(n)
	if !sml.IsMain(v.ns.Space(n)) {
		return nil
	}
	local := n.Local()
	if local == "conditionalFormatting" {
		v.sqref, _ = n.Attr("sqref")
	}
	for name, value := range n.AttrsSeq() {
		if sml.IsDxfAttr(local, name) {
			r := DxfRef{Part: v.part, Element: local, Attr: name, Value: value}
			if local == "cfRule" {
				r.Sqref = v.sqref
			}
			v.refs = append(v.refs, r)
		}
	}
	return nil
}

// End pops the element's namespace declarations.
func (v *dxfScan) End(*tree.Node) error {
	v.ns.Pop()
	return nil
}

// Leaf ignores text and other leaves.
func (v *dxfScan) Leaf(*tree.Node) error { return nil }

// scanDxfRefs returns the ST_DxfId attributes of src, the text of part,
// in document order, read with tree.ScanString (no tree, so a
// worksheet's sheetData is never parsed); a text without "xfId" holds
// none and is not tokenised. ok is false when src is not well formed:
// the caller skips the part, since no consumer can read a reference
// from it (contract §10: a defect elsewhere never blocks an op).
func scanDxfRefs(part, src string) (refs []DxfRef, ok bool) {
	if !strings.Contains(src, "xfId") {
		return nil, true
	}
	v := &dxfScan{part: part}
	if err := tree.ScanString(src, v); err != nil {
		return nil, false
	}
	return v.refs, true
}

// sheetDxfRefs returns the ST_DxfId attributes of open sheet s as the
// plan's edits leave it: its top-level elements other than sheetData
// (which holds none), the overlay's in place of the base's, between
// the base's own root start and end tags (so in the scope of its
// declarations). ok is false when they are not well formed.
func sheetDxfRefs(s *Sheet) ([]DxfRef, bool) {
	var b strings.Builder
	b.WriteString(s.base[:s.lay.contentStart])
	for _, c := range s.lay.children {
		if _, over := s.elems[c.local]; over || c.local == "sheetData" {
			continue
		}
		b.WriteString(s.base[c.start:c.end])
	}
	for _, local := range slices.Sorted(maps.Keys(s.elems)) {
		b.WriteString(s.elems[local])
	}
	b.WriteString(s.base[s.lay.contentEnd:])
	return scanDxfRefs(s.ref.Part, b.String())
}

// partDxfRefs returns the ST_DxfId attributes of part name as the plan
// has left it: an open sheet through sheetDxfRefs, any other part
// through partText. ok is false for a part that cannot be read or is
// not well formed. A read past the package's limits is an error
// (opc.ErrLimit), never a skipped part.
func (w *Workspace) partDxfRefs(name string) ([]DxfRef, bool, error) {
	if s, open := w.open[opc.PartKey(name)]; open {
		refs, ok := sheetDxfRefs(s)
		return refs, ok, nil
	}
	var refs []DxfRef
	ok := false
	read, err := w.partText(name, func(src string) { refs, ok = scanDxfRefs(name, src) })
	return refs, read && ok, err
}

// partText calls fn with the text of part name, a part no sheet holds
// open, as the plan has left it: a part the plan changed or added from
// its current bytes, any other from its original string, forgotten
// after fn returns (opc.Part.Forget), so a pass over every worksheet
// holds one at a time. It reports false, without calling fn, for a
// part that cannot be read; a read past the package's limits is an
// error (opc.ErrLimit).
func (w *Workspace) partText(name string, fn func(src string)) (bool, error) {
	pt, err := w.pkg.Part(name)
	if err != nil {
		return false, nil
	}
	changed, err := pt.Modified()
	if err != nil {
		return false, limitErr(err)
	}
	src, orig := "", false
	if !changed {
		src, orig, err = pt.OriginalString()
		if err != nil {
			return false, limitErr(err)
		}
		defer pt.Forget()
	}
	if !orig {
		b, err := pt.Bytes()
		if err != nil {
			return false, limitErr(err)
		}
		src = string(b)
	}
	fn(src)
	return true, nil
}

// limitErr returns err when it is the package's read limit
// (opc.ErrLimit), and nil for any other read error (the part is
// skipped).
func limitErr(err error) error {
	if errors.Is(err, opc.ErrLimit) {
		return err
	}
	return nil
}

// dxfRefs calls fn with every ST_DxfId attribute of the parts the
// workbook reaches through relationships that can hold one
// (dxfRootRel), part by part in part key order, each part's in document
// order. A part that cannot be read is skipped (partDxfRefs); the
// package's read limits are an error.
func (w *Workspace) dxfRefs(fn func(DxfRef)) error {
	parts := map[string]string{}
	w.reach("/", "", func(r opc.Relationship, target string) {
		if _, ok := dxfRootRel(r.Type); ok {
			parts[opc.PartKey(target)] = target
		}
	})
	for _, k := range slices.Sorted(maps.Keys(parts)) {
		refs, ok, err := w.partDxfRefs(parts[k])
		if err != nil {
			return err
		}
		if !ok {
			continue
		}
		for _, r := range refs {
			fn(r)
		}
	}
	return nil
}

// dxfScanFrom returns the dxfs indexes of at least from that a
// reference in the workbook names, each with the first reference
// naming it (dxfRefs order).
func (w *Workspace) dxfScanFrom(from int) (map[int]DxfRef, error) {
	named := map[int]DxfRef{}
	err := w.dxfRefs(func(r DxfRef) {
		if id, ok := sml.ParseIndex(r.Value); ok && id >= from {
			if _, seen := named[id]; !seen {
				named[id] = r
			}
		}
	})
	return named, err
}

// DxfTaken is WithDxf's error for a format it would append at index ID
// of the dxfs list when a reference the workbook already holds (Ref)
// names that index: the reference would take the plan's format
// (ruling C13). The op refuses with unreadable_target at the rule's
// dxf.
type DxfTaken struct {
	ID  int
	Ref DxfRef
}

// Error implements error: the refusal's detail.
func (e *DxfTaken) Error() string {
	return e.Ref.What() + " the plan does not edit names dxfs entry " + e.Ref.Value + ", which does not exist; the tool does not add a format there"
}

// dxfNamedAt returns *DxfTaken when a reference the workbook holds
// names dxfs index id, the index WithDxf is about to append at. The
// plan's first append scans the workbook once (dxfScanFrom from id, the
// end of the list as the input had it) and keeps the result; a later
// append that hits it scans again, so a reference the plan has removed
// since no longer blocks, and keeps the new result.
func (st *Styles) dxfNamedAt(id int) error {
	if !st.named.done {
		ids, err := st.w.dxfScanFrom(id)
		if err != nil {
			return err
		}
		st.named = dxfNamedSet{done: true, from: id, ids: ids}
	}
	if _, hit := st.named.ids[id]; !hit {
		return nil
	}
	ids, err := st.w.dxfScanFrom(st.named.from)
	if err != nil {
		return err
	}
	st.named.ids = ids
	if r, hit := st.named.ids[id]; hit {
		return &DxfTaken{ID: id, Ref: r}
	}
	return nil
}

// dxfNamedSet is the result of the plan's scan for references at or
// past the end of the dxfs list (dxfNamedAt).
type dxfNamedSet struct {
	// done is set once the scan has run; from is the index it started
	// at and ids what it found.
	done bool
	from int
	ids  map[int]DxfRef
}
