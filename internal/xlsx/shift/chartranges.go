package shift

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// guardCharts refuses e when a chart or chartEx part of the workbook, on
// whichever sheet it is drawn, holds a range the edit moves (ChartRange):
// the tool does not rewrite charts. The refusal names the range and its
// part. A chart that does not mention the sheet is not read further, one
// that cannot be read is a defect of the input the edit leaves as it is
// (contract §10), and a package whose content types cannot be read has no
// chart.
func guardCharts(ws *edit.Workspace, e formula.Edit) error {
	pkg := ws.Package()
	ct, err := pkg.ContentTypes()
	if err != nil {
		return nil //nolint:nilerr // a package that types no part has no chart
	}
	for _, part := range pkg.Names() {
		typ, _ := ct.Lookup(part)
		if typ != ctypes.CTDrawingmlChart && typ != ctypes.CTMsOfficeChartex {
			continue
		}
		text, err := ws.PartText(part)
		if err != nil || !mayName(text, e.Sheet) {
			continue
		}
		moved, err := ChartRange(text, ws.Order(), e)
		if err == nil && moved != "" {
			return &Refused{Construct: fmt.Sprintf("the chart range %s (%s)", moved, part)}
		}
	}
	return nil
}

// ChartRange returns the first formula of a chart or chartEx part (xml
// its whole text) that e would change or cannot rewrite, "" when there
// is none: the text of its f, nf and sqref elements (c:f, cx:f, cx:nf, and
// the extensions' c15:f and c15:sqref).
// order is the workbook's sheets in tab order. A reference with no sheet
// names no cell in a chart and is passed over.
func ChartRange(xml string, order []string, e formula.Edit) (string, error) {
	// "?" is no sheet's name, so a reference without one stays.
	v := &chartVisitor{sheets: formula.Sheets{Own: "?", Order: order}, edit: e}
	if err := tree.ScanString(xml, v); err != nil {
		return "", err
	}
	return v.moved, nil
}

// chartVisitor finds the first formula of a chart part that edit moves.
type chartVisitor struct {
	sheets formula.Sheets
	edit   formula.Edit
	// depth is the open elements, formula the depth of the open
	// f, nf or sqref element (0 for none).
	depth, formula int
	text           strings.Builder
	moved          string
}

// Start notes the start of a formula.
func (v *chartVisitor) Start(n *tree.Node) error {
	v.depth++
	if name := n.Local(); (name == "f" || name == "nf" || name == "sqref") && v.formula == 0 {
		v.formula = v.depth
		v.text.Reset()
	}
	return nil
}

// Leaf collects a formula's text.
func (v *chartVisitor) Leaf(n *tree.Node) error {
	if v.formula > 0 {
		v.text.WriteString(n.Data())
	}
	return nil
}

// End shifts a complete formula and keeps the first one that changes.
func (v *chartVisitor) End(_ *tree.Node) error {
	if v.formula == v.depth {
		v.formula = 0
		if v.moved == "" {
			text := v.text.String()
			if out, err := formula.Shift(text, v.sheets, v.edit); err != nil || out != text {
				v.moved = text
			}
		}
	}
	v.depth--
	return nil
}
