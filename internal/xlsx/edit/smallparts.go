package edit

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The small parts, parsed as trees. This is the one file of the package
// that parses a part (internal/archtest: xlsxTreeFiles): the workbook and
// table parts. smallTree refuses a worksheet or the shared strings.

// smallTree returns the tree of a small part of the working copy (the
// workbook, styles, a table). It refuses the parts the streaming rule
// keeps out of trees: worksheets and the shared strings.
func (w *Workspace) smallTree(part string) (*tree.Document, error) {
	if w.big[opc.PartKey(part)] {
		return nil, fmt.Errorf("edit: %s is never parsed into a tree", part)
	}
	return w.core.Tree(part)
}

// defaultStylesRoot returns the styleSheet root of DefaultStyles in
// namespace ns, parsed on its own: the lists a workbook without a styles
// part plans against before the part is added (Workspace.Styles).
func defaultStylesRoot(ns string) (*tree.Node, error) {
	doc, err := tree.ParseString(DefaultStyles(ns))
	if err != nil {
		return nil, fmt.Errorf("edit: the default styles part: %w", err)
	}
	return doc.Root(), nil
}

// mainPartError is the error for the workbook part called name ("" when
// no relationship names one) that cannot be found or read, because of
// cause: opc's one wording (rule R7).
func mainPartError(name string, cause error) error {
	if name == "" {
		return &opc.MainPartError{Kind: sml.MainKind}
	}
	return &opc.MainPartError{Kind: sml.MainKind, Name: name, Err: cause}
}

// readBook reads the workbook tree: its sheets in tab order (with their
// relationship's part and kind), workbookPr@date1904 and
// calcPr@fullCalcOnLoad. A sheet whose relationship or part is missing
// is listed with Part "" (an op on it is unreadable_target).
func (w *Workspace) readBook() error {
	doc, err := w.smallTree(w.wb)
	if err != nil {
		return mainPartError(w.wb, err)
	}
	root := doc.Root()
	if root == nil || !sml.IsMain(root.Space()) || root.Local() != "workbook" {
		return w.pkg.WrongRoot(sml.MainKind, w.wb, "workbook")
	}
	rels, err := w.pkg.Rels(w.wb)
	if err != nil {
		return err
	}
	// One pass over the relationships: opc.Rels.Get walks them all, so a
	// Get per sheet is quadratic in the sheets, hence RelsByID, built once.
	byID := sml.RelsByID(rels)
	w.sheets = w.sheets[:0]
	w.date1904 = false
	for e := range root.ElementsSeq() {
		if !sml.IsMain(e.Space()) {
			continue
		}
		switch e.Local() {
		case "workbookPr":
			v, _ := e.Attr("date1904")
			w.date1904 = sml.IsTrue(v)
		case "calcPr":
			v, _ := e.Attr("fullCalcOnLoad")
			w.fullCalc = sml.IsTrue(v)
		case "sheets":
			for _, ent := range sml.SheetEntries(e) {
				part, kind, _ := sml.ResolveSheet(ent, rels, byID, w.pkg)
				ref := SheetRef{Index: len(w.sheets), Name: ent.Name, State: ent.State, ID: ent.SheetID, RID: ent.RID, Part: part}
				switch kind {
				case sml.KindWorksheet:
					ref.Kind = KindWorksheet
				case sml.KindChartsheet:
					ref.Kind = KindChartsheet
				case sml.KindMissing:
					ref.Kind = KindMissing
				default:
					ref.Kind = KindOther
				}
				w.sheets = append(w.sheets, ref)
			}
		}
	}
	for _, s := range w.sheets {
		if s.Part != "" && s.Kind == KindWorksheet {
			w.big[opc.PartKey(s.Part)] = true
		}
	}
	for _, r := range rels.All() {
		if ctypes.Is(r.Type, ctypes.RelSharedStrings) && !r.External() {
			if p, err := rels.TargetPart(r); err == nil {
				w.sst = p
				w.big[opc.PartKey(p)] = true
			}
		}
	}
	return nil
}

// TableRef is one table (a ListObject) as its part stores it.
type TableRef struct {
	// Name is table@displayName (the name formulas and `table:` use);
	// Part the table part; Sheet the name of the sheet it is on.
	Name, Part, Sheet string
	// Ref is table@ref, normalised (header and totals rows included).
	Ref formula.Range
	// HeaderRows is headerRowCount (default 1); TotalsRows totalsRowCount
	// (default 0).
	HeaderRows, TotalsRows int
	// Columns are the tableColumn names, in order.
	Columns []string
}

// Tables returns the tables of sheet (by name, ignoring case), in the
// order of the sheet's relationships. A table part that cannot be read
// is left out: an op that needs it refuses on its own target.
func (w *Workspace) Tables(sheetName string) ([]TableRef, error) {
	ref, ok := w.SheetRef(sheetName)
	if !ok {
		return nil, fmt.Errorf("%w: sheet %s", ErrNotFound, sheetName)
	}
	if ref.Part == "" {
		return nil, nil
	}
	rels, err := w.pkg.Rels(ref.Part)
	if err != nil {
		return nil, &Unreadable{Target: model.SheetID(ref.Name), Detail: "its relationships cannot be read: " + err.Error()}
	}
	var out []TableRef
	for _, r := range rels.All() {
		// ctypes.Is, as read finds tables: Strict files use the
		// purl.oclc.org relationship type.
		if !ctypes.Is(r.Type, ctypes.RelTable) || r.External() {
			continue
		}
		p, err := rels.TargetPart(r)
		if err != nil || !w.pkg.Has(p) {
			continue
		}
		doc, err := w.smallTree(p)
		if err != nil {
			continue
		}
		tbl, err := sml.ParseTable(doc.Root())
		if err != nil {
			continue
		}
		out = append(out, TableRef{Name: tbl.Name, Part: p, Sheet: ref.Name, Ref: tbl.Ref, HeaderRows: tbl.HeaderRows, TotalsRows: tbl.TotalsRows, Columns: tbl.Columns})
	}
	return out, nil
}

// TableNamed returns the stored name of the workbook's table named name
// (ignoring case), and false when no worksheet has one. A worksheet
// whose tables cannot be read is passed over. The names are read once
// and again after a part is added or deleted.
func (w *Workspace) TableNamed(name string) (string, bool) {
	if w.tableNames == nil {
		w.tableNames = map[string]string{}
		for _, s := range w.sheets {
			if s.Kind != KindWorksheet {
				continue
			}
			tables, err := w.Tables(s.Name)
			if err != nil {
				continue
			}
			for _, t := range tables {
				if key := casefold.Simple(t.Name); w.tableNames[key] == "" {
					w.tableNames[key] = t.Name
				}
			}
		}
	}
	stored := w.tableNames[casefold.Simple(name)]
	return stored, stored != ""
}

// WorkbookTree returns the workbook part's tree for reading. Changes go
// through WorkbookHandle, which declares them.
func (w *Workspace) WorkbookTree() (*tree.Document, error) { return w.smallTree(w.wb) }

// SmallTree returns the tree of a small part (styles, a table, a
// drawing) for reading; a worksheet or the shared strings is refused.
// Changes go through the edit core (Core().Part), which declares them.
func (w *Workspace) SmallTree(part string) (*tree.Document, error) { return w.smallTree(part) }

// insertSmall inserts frag, one element named local and its content,
// all written unprefixed (the main namespace is bound as the default
// while it parses), as the last member of its slot in container c
// (complex type typ) of small part part: the edit core's Parse, SlotEnd
// and Insert, so the element lands where the schema orders it, in the
// part's own main namespace (Transitional or Strict).
func (w *Workspace) insertSmall(part string, c *tree.Node, typ, local, frag string) error {
	return w.insertSmallEach(part, c, typ, local, []string{frag})
}

// insertSmallEach is insertSmall for several fragments, inserted in
// order as the last members of their slot: the slot's end is found
// once, so the cost is linear in the container and the fragments.
func (w *Workspace) insertSmallEach(part string, c *tree.Node, typ, local string, frags []string) error {
	ns := sml.NSMain
	if c.Space() == sml.NSStrict {
		ns = sml.NSStrict
	}
	nodes := make([]*tree.Node, len(frags))
	for i, frag := range frags {
		parsed, err := w.core.Parse(c, []byte(frag), map[string]string{"": ns})
		if err != nil {
			return err
		}
		if len(parsed) != 1 {
			return fmt.Errorf("edit: %s: the fragment is not one element", local)
		}
		nodes[i] = parsed[0]
	}
	pos, err := w.core.SlotEnd(c, typ, SML.Name(local), true, nil, nil)
	if err != nil {
		return err
	}
	// SlotEnd's front is before the first later element, or the end:
	// inserting each node there keeps their order.
	for _, n := range nodes {
		if err := w.core.Insert(part, pos, n, nil); err != nil {
			return err
		}
	}
	return nil
}
