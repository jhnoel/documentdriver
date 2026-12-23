package edit

import (
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Styles is the working copy's styles part (xl/styles.xml), a small part
// edited as a tree through the edit core. This file is the designer-owned
// shell: it reads the lists into a StyleTable, asks the pure kernel
// (stylekernel.go: PlanFormat, PlanNumFmt, NumFmtOf; kernel K6) what to
// do, and appends what the plan says (numFmt, font, fill, xf), updating
// each list's count. It never reorders, rewrites or removes an entry, so
// every existing s index keeps its meaning.
type Styles struct {
	w *Workspace
	// part is the styles part's name; "" while a workbook without one
	// plans against DefaultStyles, until apply adds it (in namespace
	// ns) on the first entry a plan appends.
	part, ns string
	h        *core.Handle
	table    StyleTable
	// cellStyleXfs is the number of cellStyleXfs entries (-1 when the
	// part has none), for checkBase.
	cellStyleXfs int
	// missing are the lists of DefaultStyles (whole elements) a styles
	// part without cellXfs lacks, planned against and added by open
	// (planDefaults).
	missing []string
	// dxfsIn is the dxfs list as the plan found it (recorded by
	// WithDxf before its first append), and added is set when this plan
	// added the part (open): dropMadeDxfs restores them.
	dxfsIn dxfsInput
	added  bool
	// named is the plan's scan for references past the end of the
	// dxfs list (dxfNamedAt, ruling C13).
	named dxfNamedSet
}

// CellFormat is a set of formatting changes (range.format). A nil field
// leaves that property as the base xf has it.
type CellFormat struct {
	// NumberFormat is a format code ("0.00", "yyyy-mm-dd"); a built-in
	// code is written as its built-in id.
	NumberFormat *string
	// Bold, Italic and Underline (single) set the font's b, i and u.
	Bold, Italic, Underline *bool
	// Color is the font colour and Fill a solid fill, each "RRGGBB"
	// (written as rgb="FFRRGGBB", upper case).
	Color, Fill *string
	// Align is alignment@horizontal and Valign alignment@vertical, as
	// ST_HorizontalAlignment and ST_VerticalAlignment spell them; Wrap is
	// alignment@wrapText.
	Align, Valign *string
	Wrap          *bool
	// Border is every edge's style (ST_BorderStyle; "none" removes the
	// edges) and BorderColor its colour, RRGGBB (nil: automatic).
	Border, BorderColor *string
}

// ErrNoStyles is returned by Styles for a Strict workbook without a
// styles part (an op that needs one refuses with unreadable_target).
var ErrNoStyles = errors.New("edit: the workbook has no styles part")

// Styles returns the styles part, opened on first use; *Unreadable when
// it does not parse or has no cellXfs. A transitional workbook without
// a styles part gets DefaultStyles, whose entry 0 is what the missing
// part meant: nothing is added until a plan appends an entry (apply),
// so a format that changes nothing still writes nothing. A Strict
// workbook without one is ErrNoStyles (the part would be the first
// Strict part this tool writes).
func (w *Workspace) Styles() (*Styles, error) {
	if w.styles != nil {
		return w.styles, nil
	}
	rels, err := w.pkg.Rels(w.wb)
	if err != nil {
		return nil, err
	}
	part := ""
	// ctypes.Is, not the exact type: Strict workbooks name the styles
	// part with the purl.oclc.org relationship type.
	for _, r := range rels.All() {
		if !ctypes.Is(r.Type, ctypes.RelStyles) {
			continue
		}
		if p, err := rels.TargetPart(r); err == nil && !r.External() && w.pkg.Has(p) {
			part = p
			break
		}
	}
	var root *tree.Node
	ns := ""
	if part == "" {
		wb, err := w.namesRoot()
		if err != nil {
			return nil, err
		}
		if ns = wb.Space(); ns != sml.NSMain {
			return nil, ErrNoStyles
		}
		if root, err = defaultStylesRoot(ns); err != nil {
			return nil, err
		}
	} else {
		doc, err := w.smallTree(part)
		if err != nil {
			return nil, &Unreadable{Target: part, Detail: "the styles part cannot be read: " + err.Error()}
		}
		root = doc.Root()
	}
	if root == nil || !sml.IsMain(root.Space()) || root.Local() != "styleSheet" {
		return nil, &Unreadable{Target: part, Detail: "the styles part has no cellXfs"}
	}
	st := &Styles{w: w, part: part, ns: ns, table: cellfmt.ReadLists(root), cellStyleXfs: -1}
	ambiguous := st.table.Ambiguous
	if c := sml.MainChild(root, "cellStyleXfs"); c != nil {
		xfs, ok := sml.Entries(c, "xf")
		if !ok && ambiguous == "" {
			ambiguous = "cellStyleXfs"
		}
		st.cellStyleXfs = len(xfs)
	}
	if ambiguous != "" {
		// An index past the AlternateContent would name an entry
		// whose position is not derived (sml.Entries).
		return nil, &Unreadable{Target: part, Detail: "the styles part's " + ambiguous + " holds an mc:AlternateContent whose branches differ in entries"}
	}
	if part != "" && sml.MainChild(root, "cellXfs") == nil {
		if err := st.planDefaults(root); err != nil {
			return nil, err
		}
	}
	w.styles = st
	return st, nil
}

// countXfs is the number of xf entries of root's cellStyleXfs, -1 when
// it has none.
func countXfs(root *tree.Node) int {
	c := sml.MainChild(root, "cellStyleXfs")
	if c == nil {
		return -1
	}
	n := 0
	for e := range c.ElementsSeq() {
		if e.Local() == "xf" {
			n++
		}
	}
	return n
}

// defaultLists are the lists of DefaultStyles that its cellXfs entry 0
// stands on, in CT_Stylesheet's order: what a styles part without
// cellXfs is given, each only when the part lacks it, before the first
// entry a plan appends.
var defaultLists = []string{"fonts", "fills", "borders", "cellStyleXfs", "cellXfs", "cellStyles"}

// planDefaults plans against a styles part whose styleSheet has no
// cellXfs (calamine nonstandard-xml-ns-prefix.xlsx, apache-poi
// 47889.xlsx, closedxml EmptyStyles.xlsx): every unstyled cell has the
// format cellXfs entry 0 of DefaultStyles gives (General, the default
// font), so a write that needs no style changes nothing here, and the
// lists the part lacks are taken from DefaultStyles, in the part's
// namespace, and written (open) only when a plan first appends an
// entry. A cell whose style names an entry is still a defect: checkBase
// refuses it (contract section 10).
func (st *Styles) planDefaults(root *tree.Node) error {
	def, err := defaultStylesRoot(root.Space())
	if err != nil {
		return err
	}
	dt := cellfmt.ReadLists(def)
	for _, name := range defaultLists {
		if sml.MainChild(root, name) != nil {
			continue
		}
		st.missing = append(st.missing, string(sml.MainChild(def, name).Bytes()))
		switch name {
		case "fonts":
			st.table.Fonts = dt.Fonts
		case "fills":
			st.table.Fills = dt.Fills
		case "borders":
			st.table.Borders = dt.Borders
		case "cellStyleXfs":
			st.cellStyleXfs = countXfs(def)
		case "cellXfs":
			st.table.XFs = dt.XFs
		}
	}
	return nil
}

// Count returns the number of cellXfs entries: a valid s is below it.
func (st *Styles) Count() int { return len(st.table.XFs) }

// NumFmt returns the number format of cellXfs entry xf: its id and its
// code (a built-in's from numfmt.BuiltIn), ok false when xf is out of
// range or the code cannot be found.
func (st *Styles) NumFmt(xf int) (id int, code string, ok bool) { return NumFmtOf(st.table, xf) }

// checkBase is *Unreadable when cellXfs entry xf cannot be the base of a
// new entry: it does not exist, or names a font, fill, border or cell
// style the part does not have. A new entry would copy the broken reference, a
// fault the input had once made twice (the gate counts it introduced);
// the target is too broken to edit safely (contract §10).
func (st *Styles) checkBase(xf int) error {
	bad := func(detail string) error {
		if st.part == "" {
			return &Unreadable{Target: st.w.wb, Detail: detail + " (the workbook has no styles part)"}
		}
		return &Unreadable{Target: st.part, Detail: detail}
	}
	if xf < 0 || xf >= len(st.table.XFs) {
		return bad(fmt.Sprintf("the cell's style %d is not in cellXfs (%d entries)", xf, len(st.table.XFs)))
	}
	tag := st.table.XFs[xf]
	tok, terr := xmlscan.Next(tag, 0)
	if terr != nil {
		return bad("cellXfs entry " + strconv.Itoa(xf) + " cannot be read")
	}
	borders := len(st.table.Borders)
	if borders == 0 {
		borders = -1 // a part without borders gets its first with the edit
	}
	for _, c := range []struct {
		attr string
		n    int
	}{{"fontId", len(st.table.Fonts)}, {"fillId", len(st.table.Fills)}, {"borderId", borders}, {"xfId", st.cellStyleXfs}} {
		v, ok := "", false
		if a, found := xmlscan.FindAttr(tag, tok, c.attr); found {
			v, ok = a.Value(tag), true
		}
		if c.n < 0 {
			continue
		}
		if !ok {
			v = "0" // the schema default
		}
		if id, err := strconv.Atoi(v); err != nil || id < 0 || id >= c.n {
			return bad(fmt.Sprintf("cellXfs entry %d has %s=%s, the list has %d", xf, c.attr, v, c.n))
		}
	}
	return nil
}

// WithNumFmt returns the index of a cellXfs entry that is xf with its
// number format set to id (built-in) and applyNumberFormat="1",
// interning it. It is how a date written into a cell without a date
// format gets format 14 (date), 22 (date and time) or 21 (time)
// (decision 9, survey W7).
func (st *Styles) WithNumFmt(xf, id int) (int, error) {
	if err := st.checkBase(xf); err != nil {
		return 0, err
	}
	p, err := PlanNumFmt(st.table, xf, id)
	if err != nil {
		return 0, err
	}
	return st.apply(p)
}

// WithFormat returns the index of a cellXfs entry that is xf with f
// applied (and the matching apply* attributes set), interning it and
// any font, fill or numFmt it needs. A bad value is an error that
// changes nothing. An xf that already holds f (Holds) is given back as
// it is, without checkBase: nothing is copied from it.
func (st *Styles) WithFormat(xf int, f CellFormat) (int, error) {
	if st.Holds(xf, f) {
		return xf, nil
	}
	if err := st.checkBase(xf); err != nil {
		return 0, err
	}
	p, err := PlanFormat(st.table, xf, f)
	if err != nil {
		return 0, err
	}
	return st.apply(p)
}

// apply appends what plan p says, in list order, and returns p.XF. A
// new cellXfs entry whose index a style of the input already names is
// *Unreadable, nothing appended (xfNamedAt, ruling C18).
func (st *Styles) apply(p StylePlan) (int, error) {
	if p.NewNumFmt == "" && p.NewFont == "" && p.NewFill == "" && p.NewBorder == "" && p.NewXF == "" {
		return p.XF, nil
	}
	if p.NewXF != "" {
		if err := st.xfNamedAt(p.XF); err != nil {
			return 0, err
		}
	}
	if err := st.open(); err != nil {
		return 0, err
	}
	add := st.appendMember
	if err := add("numFmts", "x:CT_NumFmts", "numFmt", p.NewNumFmt); err != nil {
		return 0, err
	}
	if err := add("fonts", "x:CT_Fonts", "font", p.NewFont); err != nil {
		return 0, err
	}
	if err := add("fills", "x:CT_Fills", "fill", p.NewFill); err != nil {
		return 0, err
	}
	if err := add("borders", "x:CT_Borders", "border", p.NewBorder); err != nil {
		return 0, err
	}
	if err := add("cellXfs", "x:CT_CellXfs", "xf", p.NewXF); err != nil {
		return 0, err
	}
	st.table = cellfmt.ReadLists(st.h.Elem(0))
	return p.XF, nil
}

// open makes the styles part editable: added (DefaultStyles in the
// workbook's namespace) when the workbook has none, its handle taken
// from the edit core, and the lists a part without cellXfs lacks
// (planDefaults) inserted where CT_Stylesheet puts them.
func (st *Styles) open() error {
	if st.part == "" {
		name, err := st.w.addStylesPart(st.ns)
		if err != nil {
			return err
		}
		st.part, st.added = name, true
	}
	if st.h == nil {
		h, err := st.w.core.Part(st.part)
		if err != nil {
			return err
		}
		st.h = h
	}
	for len(st.missing) > 0 {
		x := st.missing[0]
		name := x[1:strings.IndexAny(x, " >")]
		if err := st.w.insertSmall(st.part, st.h.Elem(0), "x:CT_Stylesheet", name, x); err != nil {
			return err
		}
		st.missing = st.missing[1:]
	}
	return nil
}

// appendMember appends element x ("" for none) to the root's container
// list (of schema type ctype, members named member), creating the
// container where CT_Stylesheet puts it when the part has none, and
// sets the container's count to its number of entries (sml.Entries). The part must
// be open.
func (st *Styles) appendMember(container, ctype, member, x string) error {
	if x == "" {
		return nil
	}
	root := st.h.Elem(0)
	c := sml.MainChild(root, container)
	if c == nil {
		if err := st.w.insertSmall(st.part, root, "x:CT_Stylesheet", container, `<`+container+` count="0"></`+container+`>`); err != nil {
			return err
		}
		c = sml.MainChild(root, container)
	}
	if err := st.w.insertSmall(st.part, c, ctype, member, x); err != nil {
		return err
	}
	// count is the number of entries (an mc:AlternateContent is its
	// Fallback's members), what the index of the member just added is
	// one below; a count the input had wrong is corrected, as the
	// element is rewritten here anyway.
	entries, _ := sml.Entries(c, member)
	return st.h.SetAttr(core.Path{SML.Name(container)}, "count", strconv.Itoa(len(entries)))
}
