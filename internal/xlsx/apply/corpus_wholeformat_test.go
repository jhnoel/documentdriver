package apply

import (
	"errors"
	"maps"
	"path/filepath"
	"slices"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// wholeTargetsPerSheet caps the col runs and the rows a sheet sends back.
const wholeTargetsPerSheet = 12

// TestWholeFormatCorpus: on every corpus workbook, every sheet's whole
// columns and rows are sent back their own values, and nothing is
// written (docs/contract.md §9). Per sheet (up to wholeTargetsPerSheet
// col runs and rows each): range.format on one column inside each col
// run (the middle one, so a split would show) with the fields its style
// shows, on each row with a format of its own with its style's fields,
// on a column without a run and a row without a format with italic
// false; each field is kept only when the target's style and every
// stored cell in the range already have it (Styles.Holds), so the plan
// changes nothing. column.format sends each run's width and hidden back,
// row.format each row's custom height and hidden. A sheet's plan that
// is refused is counted by code; one that writes fails the file, with
// the target that wrote.
func TestWholeFormatCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := corpustest.Files(xlsxFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		targets, why := wholeTargets(f.Path)
		if why != "" {
			(*r)["skipped: "+why]++
			return
		}
		for name, specs := range targets {
			if len(specs) == 0 {
				continue
			}
			(*r)["sheets"]++
			(*r)["targets"] += len(specs)
			got, err := Run(f.Path, ops.NewPlan(specs...), Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
			if err != nil {
				(*r)["refused "+errorCode(err)]++
				continue
			}
			if got.Saved == "" && len(got.Parts) == 0 {
				(*r)["no-op"]++
				continue
			}
			(*r)["WROTE"]++
			for _, s := range specs {
				one, err := Run(f.Path, ops.NewPlan(s), Options{Out: filepath.Join(t.TempDir(), "one.xlsx")})
				if err == nil && one.Saved != "" {
					t.Errorf("sheet %s: %s writes %v", name, specString(s), one.Parts)
				}
			}
		}
	})
	if corpustest.Sharded() {
		return
	}
	total := map[string]int{}
	for _, r := range res {
		for k, n := range r.Value {
			total[k] += n
		}
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%-40s %d", k, total[k])
	}
	if total["targets"] == 0 {
		t.Error("no corpus sheet sent anything back")
	}
}

// errorCode is err's contract code, or "other".
func errorCode(err error) string {
	var e *cli.Error
	if errors.As(err, &e) {
		return e.Code
	}
	return "other"
}

// specString is a spec as JSON, for a failure message.
func specString(s ops.Spec) string {
	b, err := cli.Marshal(s)
	if err != nil {
		return err.Error()
	}
	return string(b)
}

// wholeTargets returns, by sheet, the send-back specs of
// TestWholeFormatCorpus for the workbook at path, or why it has none
// (a package, workbook or styles part that does not open).
func wholeTargets(path string) (map[string][]ops.Spec, string) {
	pkg, err := opc.Open(path)
	if err != nil {
		return nil, "package"
	}
	ws, err := edit.New(pkg)
	if err != nil {
		return nil, "workbook"
	}
	st, err := ws.Styles()
	if err != nil {
		return nil, "styles"
	}
	out := map[string][]ops.Spec{}
	for _, ref := range ws.Sheets() {
		if _, err := model.ParseRef(model.Cols(ref.Name, 1, 1)); err != nil {
			continue // a name a plan cannot address (trailing spaces)
		}
		s, err := ws.Sheet(ref.Name)
		if err != nil {
			continue // not a worksheet, or unreadable: other suites count it
		}
		out[ref.Name] = sheetTargets(s, st)
	}
	return out, ""
}

// sheetTargets is wholeTargets for one sheet.
func sheetTargets(s *edit.Sheet, st *edit.Styles) []ops.Spec {
	name := s.Name()
	var specs []ops.Spec
	cols, _, err := s.Element("cols")
	if err != nil {
		return nil
	}
	var runs []sheet.ColRun
	if cols != "" {
		if _, runs, err = sheet.ColRuns(cols); err != nil {
			return nil
		}
	}
	attr := func(t xmlscan.Token, n string) (string, bool) {
		a, ok := xmlscan.FindAttr(cols, t, n)
		if !ok {
			return "", false
		}
		return a.Value(cols), true
	}
	free, styled := 1, []int{0}
	for i, run := range runs {
		if run.Min == free {
			free = run.Max + 1
		}
		v, ok := attr(run.Tag, "style")
		xf, err := strconv.Atoi(v)
		if ok && err != nil {
			return nil // a style that does not parse: nothing holds
		}
		styled = append(styled, xf)
		if i >= wholeTargetsPerSheet {
			continue
		}
		c := (run.Min + run.Max) / 2
		if f, ok := heldFormat(s, st, []int{xf}, 1, c, formula.MaxRows, c); ok {
			specs = append(specs, rangeFormat(model.Cols(name, c, c), f))
		}
		cf := &ops.ColumnFormat{At: ops.AtCols(model.Cols(name, c, c))}
		if w, ok := attr(run.Tag, "width"); ok {
			cw, _ := attr(run.Tag, "customWidth")
			if n, err := strconv.ParseFloat(w, 64); err == nil && sml.IsTrue(cw) && n >= 0 && n <= 255 {
				cf.Width = &n
			}
		}
		h, _ := attr(run.Tag, "hidden")
		cf.Hidden = ops.Ptr(sml.IsTrue(h))
		specs = append(specs, cf)
	}
	if free <= formula.MaxCols {
		if f, ok := heldFormat(s, st, []int{0}, 1, free, formula.MaxRows, free, edit.CellFormat{Italic: ops.Ptr(false)}); ok {
			specs = append(specs, rangeFormat(model.Cols(name, free, free), f))
		}
		specs = append(specs, &ops.ColumnFormat{At: ops.AtCols(model.Cols(name, free, free)), Hidden: ops.Ptr(false)})
	}
	ix := s.Index()
	rowTargets, plain := 0, 0
	for i := 0; i < ix.Rows() && rowTargets < wholeTargetsPerSheet; i++ {
		num, _, _ := ix.Row(i)
		as, _, err := s.RowAttrs(num)
		if err != nil {
			return specs
		}
		get := func(n string) string {
			for _, a := range as {
				if a.Name == n {
					return a.Value
				}
			}
			return ""
		}
		rf := &ops.RowFormat{At: ops.AtRows(model.Rows(name, num, num)), Hidden: ops.Ptr(sml.IsTrue(get("hidden")))}
		if ht, err := strconv.ParseFloat(get("ht"), 64); err == nil && sml.IsTrue(get("customHeight")) && ht >= 0 && ht <= 409 {
			rf.Height = &ht
		}
		if sml.IsTrue(get("customFormat")) {
			xf, err := strconv.Atoi(get("s"))
			if get("s") == "" {
				xf, err = 0, nil
			}
			if err != nil {
				continue
			}
			if f, ok := heldFormat(s, st, []int{xf}, num, 1, num, formula.MaxCols); ok {
				specs = append(specs, rangeFormat(model.Rows(name, num, num), f))
			}
		} else if plain == 0 {
			plain++
			if f, ok := heldFormat(s, st, styled, num, 1, num, formula.MaxCols, edit.CellFormat{Italic: ops.Ptr(false)}); ok {
				specs = append(specs, rangeFormat(model.Rows(name, num, num), f))
			}
		}
		specs = append(specs, rf)
		rowTargets++
	}
	return specs
}

// heldFormat returns the fields of the format of styles[0] as Shown
// gives it (or of extra when given) that every style of styles and
// every stored cell of r1:c1..r2:c2 already has, one field at a time
// (Styles.Holds); false when none is left or a cell's style does not
// parse.
func heldFormat(s *edit.Sheet, st *edit.Styles, styles []int, r1, c1, r2, c2 int, extra ...edit.CellFormat) (edit.CellFormat, bool) {
	var want edit.CellFormat
	if len(extra) > 0 {
		want = extra[0]
	} else {
		shown, _ := st.Shown(styles[0])
		want = cellFormat(shown)
		if want == (edit.CellFormat{}) {
			want.Italic = ops.Ptr(false)
		}
	}
	var cells []int
	bad := false
	if err := s.Each(r1, c1, r2, c2, func(c edit.Cell) error {
		if !c.Raw.SOK {
			bad = true
		}
		cells = append(cells, c.Raw.S)
		return nil
	}); err != nil || bad {
		return edit.CellFormat{}, false
	}
	slices.Sort(cells)
	all := append(slices.Compact(cells), styles...)
	var got edit.CellFormat
	for _, one := range splitFormat(want) {
		held := true
		for _, xf := range all {
			if !st.Holds(xf, one.f) {
				held = false
				break
			}
		}
		if held {
			one.set(&got)
		}
	}
	return got, got != (edit.CellFormat{})
}

// field is one field of a CellFormat: the format with only it, and a
// setter that copies it into another format.
type field struct {
	f   edit.CellFormat
	set func(*edit.CellFormat)
}

// splitFormat returns f's set fields one at a time (border with its
// colour).
func splitFormat(f edit.CellFormat) []field {
	var out []field
	add := func(set func(dst *edit.CellFormat, src edit.CellFormat)) {
		var one edit.CellFormat
		set(&one, f)
		if one != (edit.CellFormat{}) {
			out = append(out, field{one, func(dst *edit.CellFormat) { set(dst, one) }})
		}
	}
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.NumberFormat = s.NumberFormat })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Bold = s.Bold })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Italic = s.Italic })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Underline = s.Underline })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Color = s.Color })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Fill = s.Fill })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Align = s.Align })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Valign = s.Valign })
	add(func(d *edit.CellFormat, s edit.CellFormat) { d.Wrap = s.Wrap })
	add(func(d *edit.CellFormat, s edit.CellFormat) {
		if s.Border != nil {
			d.Border, d.BorderColor = s.Border, s.BorderColor
		}
	})
	return out
}

// cellFormat is a shown format as range.format's edit fields.
func cellFormat(f cellfmt.Format) edit.CellFormat {
	return edit.CellFormat{NumberFormat: f.NumberFormat, Bold: f.Bold, Italic: f.Italic, Underline: f.Underline, Color: f.Color, Fill: f.Fill,
		Align: f.Align, Valign: f.Valign, Wrap: f.Wrap, Border: f.Border, BorderColor: f.BorderColor}
}

// rangeFormat is range.format at whole rows or columns at with f.
func rangeFormat(at string, f edit.CellFormat) *ops.RangeFormat {
	return &ops.RangeFormat{At: ops.AtRange(at), NumberFormat: f.NumberFormat, Bold: f.Bold, Italic: f.Italic, Underline: f.Underline,
		Color: f.Color, Fill: f.Fill, Align: f.Align, Valign: f.Valign, Wrap: f.Wrap, Border: f.Border, BorderColor: f.BorderColor}
}
