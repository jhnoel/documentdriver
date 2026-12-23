package create

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/apply"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// tableProperties are the w:tblPr and w:tcPr of a document's tables, as
// it holds them.
func tableProperties(t *testing.T, doc []byte) string {
	t.Helper()
	d, err := model.OpenDocument(doc)
	if err != nil {
		t.Fatal(err)
	}
	var b strings.Builder
	d.XML.Root().Walk(func(n *tree.Node) bool {
		if model.IsW(n, "tblPr") || model.IsW(n, "tcPr") {
			b.Write(n.Bytes())
			b.WriteByte('\n')
		}
		return true
	})
	return b.String()
}

// TestCreateTableCSSForms: each other form of table CSS reads as the form
// read writes, and that markup is accepted back and reads the same.
func TestCreateTableCSSForms(t *testing.T) {
	four := func(v string) string {
		return "border-top:" + v + ";border-left:" + v + ";border-bottom:" + v + ";border-right:" + v + ";"
	}
	for _, c := range []struct{ in, want string }{
		{"border:1px solid #000", four("0.75pt solid #000000")},
		{"border: #ff0000 Double 3pt", four("3pt double #FF0000")},
		{"border:0.5pt dashed", four("0.5pt dashed currentColor")},
		{"border:none", four("0.5pt none currentColor")},
		{"border:0", four("0.5pt none currentColor")},
		{"border-top:0.125pt solid #000000", "border-top:0.125pt solid #000000;"},
		{"border-top:none;border:1pt solid #000000", four("1pt solid #000000")},
		{"border:1pt solid #000000;border-top:2pt solid #000000", strings.Replace(four("1pt solid #000000"), "1pt", "2pt", 1)},
		{"padding:8px", "padding-top:6pt;padding-left:6pt;padding-bottom:6pt;padding-right:6pt;"},
		{"padding:0 5.4pt", "padding-top:0pt;padding-left:5.4pt;padding-bottom:0pt;padding-right:5.4pt;"},
		{"padding:1pt 2pt 3pt", "padding-top:1pt;padding-left:2pt;padding-bottom:3pt;padding-right:2pt;"},
		{"padding:1pt 2pt 3pt 4pt", "padding-top:1pt;padding-left:4pt;padding-bottom:3pt;padding-right:2pt;"},
		{"padding-left:1pt;padding:2pt", "padding-top:2pt;padding-left:2pt;padding-bottom:2pt;padding-right:2pt;"},
		{"width:96px", "width:72pt;"},
	} {
		width := ""
		if !strings.HasPrefix(c.want, "width") {
			width = "width:auto;"
		}
		roundTrip(t, `<table style="`+c.in+`"><tr><td>x</td></tr></table>`, `id="table:1" style="`+width+c.want+`"`)
		for _, tag := range []string{"td", "th"} {
			roundTrip(t, `<table><tr><`+tag+` style="`+c.in+`">x</`+tag+`></tr></table>`, `<td id="table:1/row:1/cell:1" style="`+c.want+`"`)
		}
	}
	roundTrip(t, `<table style="border-collapse:collapse"><tr><td>x</td></tr></table>`, `id="table:1" style="width:auto;"`)
}

// TestCreateCellTextAlign: text-align on a cell is each of its paragraphs'
// that has none, in a nested table's cells too.
func TestCreateCellTextAlign(t *testing.T) {
	roundTrip(t, `<table><tr><th style="text-align:center">a</th><td style="text-align:right"><p style="text-align:left">b</p><h2>c</h2><ul><li>d</li></ul>`+
		`<table><tr><td>e</td><td style="text-align:justify">f</td></tr></table></td><td>g</td></tr></table>`,
		`style="text-align:center;">a</p>`, `style="text-align:left;">b</p>`, `style="text-align:right;">c</h2>`, `style="text-align:right;">d</p>`,
		`style="text-align:right;">e</p>`, `style="text-align:justify;">f</p>`, `">g</p>`)
}

// TestCreateTableCSSAsOperations: border and padding are written as
// table.format and cell.format write the same values.
func TestCreateTableCSSAsOperations(t *testing.T) {
	const css = `border-top:0.75pt solid #336699;border-left:1.5pt double #336699;padding-top:4pt;padding-left:5.4pt`
	borders := &ops.TableBorders{
		Top:  &ops.TableBorder{Style: "single", Color: ops.Ptr("#336699"), Width: ops.Ptr(ops.Points(15))},
		Left: &ops.TableBorder{Style: "double", Color: ops.Ptr("#336699"), Width: ops.Ptr(ops.Points(30))},
	}
	padding := &ops.CellPadding{Top: ops.Ptr(ops.Points(80)), Left: ops.Ptr(ops.Points(108))}
	plain := created(t, `<table><tr><td>x</td></tr></table>`)
	in := filepath.Join(t.TempDir(), "in.docx")
	if err := os.WriteFile(in, plain, 0o600); err != nil {
		t.Fatal(err)
	}
	p, faults := ops.NewPlan(ops.SourceHash(cli.Hash(plain)), "Ann", ops.ChangeMode("direct"),
		&ops.FormatTable{At: "table:1", Format: ops.TableFormat{Borders: borders, Padding: padding}},
		&ops.FormatCell{At: "table:1/row:1/cell:1", Format: ops.CellFormat{Borders: borders, Padding: padding}})
	if faults != nil {
		t.Fatal(faults)
	}
	if _, err := apply.Run(in, p, apply.Options{Commit: true, Now: time.Unix(0, 0).UTC().Format(time.RFC3339)}); err != nil {
		t.Fatal(err)
	}
	formatted, err := os.ReadFile(in) //nolint:gosec // G304: a file of the test's own directory
	if err != nil {
		t.Fatal(err)
	}
	got := tableProperties(t, created(t, `<table style="`+css+`"><tr><td style="`+css+`">x</td></tr></table>`))
	if want := tableProperties(t, formatted); got != want {
		t.Errorf("create writes\n%s\nthe operations write\n%s", got, want)
	}
}

// TestCreateRefusesAllStyles: every refused style property and table
// attribute is in one answer, each once for an element name, with what
// does it.
func TestCreateRefusesAllStyles(t *testing.T) {
	_, err := Build(`<table border="1" style="color:#FF0000;border-radius:2px"><tbody><tr style="background-color:#FF0000">` +
		`<td style="line-height:2;border:1px solid black" align="right">a</td><td style="line-height:3"><p style="display:flex">b <span style="float:left">c</span></p></td></tr></tbody></table><ins>d</ins>`)
	es, ok := errors.AsType[Errors](err)
	if !ok {
		t.Fatalf("%v", err)
	}
	want := []struct{ path, msg string }{
		{"html", "attribute border on <table>: write border:0.5pt solid #000000 in the style of the <table> (table.format borders)"},
		{"html@style", "border-radius is not stored on a table: no table, row or cell operation does it; leave it out"},
		{"html@style", "color is not stored on a table: write it on the cell's <p> or on a <span> around the text (text.format)"},
		{"html@style", "background-color is not stored on a table row: write background-color on each <td> or <th> (cell.format fill)"},
		{"html", "attribute align on <td>: write text-align in its style (paragraph.format alignment)"},
		{"html@style", "border must be <width>pt <style> <color> (for example 0.5pt solid #000000)"},
		{"html@style", "line-height is not stored on a table cell: write it on the cell's <p> (paragraph.format)"},
		{"html", "unsupported paragraph CSS property display"},
		{"html", "unsupported inline CSS property float"},
	}
	if len(es) != len(want) {
		t.Fatalf("%d refusals, want %d: %v", len(es), len(want), err)
	}
	for i, w := range want {
		if e := es[i]; e.Code != "invalid_operation" || e.Path != w.path || !strings.Contains(e.Msg, w.msg) {
			t.Errorf("refusal %d: %+v, want %s at %s", i, e, w.msg, w.path)
		}
	}
	for _, in := range []string{
		`<table style="border:1px"><tr><td>a</td></tr></table>`,
		`<table style="border:solid #000000"><tr><td>a</td></tr></table>`,
		`<table style="border:0.3pt solid #000000"><tr><td>a</td></tr></table>`,
		`<table style="border:1pt solid solid"><tr><td>a</td></tr></table>`,
		`<table style="padding:1em"><tr><td>a</td></tr></table>`,
		`<table style="padding:1pt 1pt 1pt 1pt 1pt"><tr><td>a</td></tr></table>`,
		`<table><tr><td style="text-align:start">a</td></tr></table>`,
		`<table style="border-collapse:separate"><tr><td>a</td></tr></table>`,
	} {
		_, err := Build(in)
		if e, ok := errors.AsType[*Error](err); !ok || e.Path != "html@style" {
			t.Errorf("%s: %v, want one refusal at html@style", in, err)
		}
	}
}
