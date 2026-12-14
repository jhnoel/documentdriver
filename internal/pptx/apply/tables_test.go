package apply

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
)

// Tables end to end through Run, on pptxtest.MergedTableSlide: a 3 by 3
// table s3 with a column span, a row span, an empty cell and a cell
// without a text body.

// mergedTable is s3 of the merged fixture as read shows it (default
// detail, points).
const mergedTable = `{"id":"slide1/s3","kind":"other","type":"table","name":"Table 3","box":[72,108,480,87.6],` +
	`"cols":[160,160,160],"rows":[29.2,29.2,29.2],` +
	`"cells":[[{"html":"<p lang=\"en-US\">Wide</p>","column_span":2},{"merged":true},{"html":"<p lang=\"en-US\">r1c3</p>"}],` +
	`[{"html":"<p lang=\"en-US\">r2c1</p>"},{"html":"<p lang=\"en-US\">r2c2</p>"},{"html":"<p lang=\"en-US\">Tall</p>","row_span":2}],` +
	`[{"html":"<p></p>"},{},{"merged":true}]]}`

// tableJSON returns object id of slide1 as read shows it.
func tableJSON(t *testing.T, path, id string, o view.Options) string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		t.Fatal(err)
	}
	s, err := d.ReadSlide("/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	o.Slide = s.Name
	for _, ob := range s.Objects {
		if ob.ID == id {
			b, err := view.ObjectJSON(ob, o)
			if err != nil {
				t.Fatal(err)
			}
			return string(b)
		}
	}
	t.Fatalf("no object %s", id)
	return ""
}

// cellBytes returns the bytes of every a:tc of the first table on
// slide1, by row and column.
func cellBytes(t *testing.T, path string) [][]string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	pt, err := p.Part("/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	doc, err := pt.Tree()
	if err != nil {
		t.Fatal(err)
	}
	var out [][]string
	doc.Root().Walk(func(n *tree.Node) bool {
		if out != nil || !derive.Is(n, derive.PML, "graphicFrame") {
			return out == nil
		}
		tbl, _ := derive.TableElem(n)
		g := derive.ReadTable(tbl)
		for _, row := range g.Cells {
			var r []string
			for _, c := range row {
				r = append(r, string(c.Elem.Bytes()))
			}
			out = append(out, r)
		}
		return false
	})
	return out
}

// TestTableRead: read shows a table frame's grid (widths, heights) and
// its cells by row, with spans, merged-away cells marked, an empty
// cell's paragraph and nothing for a cell without a text body; units
// apply to the grid.
func TestTableRead(t *testing.T) {
	path := pptxtest.Deck(t, pptxtest.MergedTableSlide())
	if got := tableJSON(t, path, "s3", view.Options{}); got != mergedTable {
		t.Errorf("read:\n%s\nwant\n%s", got, mergedTable)
	}
	if got := tableJSON(t, path, "s3", view.Options{Units: "emu"}); !strings.Contains(got, `"cols":[2032000,2032000,2032000],"rows":[370840,370840,370840]`) {
		t.Errorf("emu:\n%s", got)
	}
	if got := tableJSON(t, path, "s3", view.Options{Detail: view.Full}); !strings.Contains(got, `"cells":[[`) || !strings.Contains(got, `"xml":"<p:graphicFrame>`) {
		t.Errorf("full detail lacks cells or xml:\n%s", got)
	}
}

// TestTableCellText: text.set and text.replace at a cell write that
// cell's text body only (every other cell's bytes are unchanged), an
// empty cell takes text, "" leaves one empty paragraph after a:bodyPr
// and a:lstStyle, changed lists the table as read shows it, and sending
// back each cell's html as read shows it writes nothing.
func TestTableCellText(t *testing.T) {
	path := pptxtest.Deck(t, pptxtest.MergedTableSlide())
	before := cellBytes(t, path)
	res, err := Run(path, []byte(`{"ops":[`+
		`{"op":"text.set","at":"slide1/s3/row:2/cell:1","html":"<p>New <b>bold</b></p>"},`+
		`{"op":"text.replace","at":"slide1/s3/row:1/cell:3","select":"c3","with":"C3"},`+
		`{"op":"text.set","at":"slide1/s3/row:3/cell:1","html":"<p>filled</p>"},`+
		`{"op":"text.set","at":"slide1/s3/row:2/cell:2","html":""}]}`), Options{})
	if err != nil {
		t.Fatal(err)
	}
	want := strings.NewReplacer(
		`<p lang=\"en-US\">r2c1</p>`, `<p>New <b>bold</b></p>`,
		`r1c3`, `r1C3`,
		`[{"html":"<p></p>"},{},`, `[{"html":"<p>filled</p>"},{},`,
		`<p lang=\"en-US\">r2c2</p>`, `<p></p>`,
	).Replace(mergedTable)
	if len(res.Changed) != 1 || string(res.Changed[0]) != want {
		t.Errorf("changed %d:\n%s\nwant\n%s", len(res.Changed), res.Changed, want)
	}
	if got := tableJSON(t, path, "s3", view.Options{}); got != want {
		t.Errorf("read back:\n%s\nwant\n%s", got, want)
	}
	after := cellBytes(t, path)
	written := map[[2]int]bool{{1, 0}: true, {0, 2}: true, {2, 0}: true, {1, 1}: true}
	for r := range before {
		for c := range before[r] {
			if !written[[2]int{r, c}] && before[r][c] != after[r][c] {
				t.Errorf("row %d cell %d changed:\n%s\n%s", r+1, c+1, before[r][c], after[r][c])
			}
		}
	}
	if got := after[1][1]; got != `<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US" dirty="0"/></a:p></a:txBody><a:tcPr/></a:tc>` {
		t.Errorf(`"" on a cell: %s`, got)
	}
	// Identity: every cell's html sent back, in one plan, writes nothing.
	var cells [][]map[string]any
	if err := json.Unmarshal([]byte(cellsOf(t, tableJSON(t, path, "s3", view.Options{}))), &cells); err != nil {
		t.Fatal(err)
	}
	var steps []string
	for r, row := range cells {
		for c, cell := range row {
			if h, ok := cell["html"].(string); ok {
				b, _ := json.Marshal(map[string]any{"op": "text.set", "at": cellAddr(r, c), "html": h})
				steps = append(steps, string(b))
			}
		}
	}
	res, err = Run(path, []byte(`{"ops":[`+strings.Join(steps, ",")+`]}`), Options{})
	if err != nil {
		t.Fatal(err)
	}
	if len(steps) != 6 || len(res.Parts) != 0 || len(res.Changed) != 0 || res.Saved != "" {
		t.Errorf("identity of %d cells: parts %v, changed %d, saved %q", len(steps), res.Parts, len(res.Changed), res.Saved)
	}
}

// cellsOf returns the cells array of a table object's JSON.
func cellsOf(t *testing.T, obj string) string {
	t.Helper()
	var o map[string]json.RawMessage
	if err := json.Unmarshal([]byte(obj), &o); err != nil {
		t.Fatal(err)
	}
	return string(o["cells"])
}

// cellAddr is the address of row r, cell c (0-based) of slide1/s3.
func cellAddr(r, c int) string {
	return "slide1/s3/row:" + strconv.Itoa(r+1) + "/cell:" + strconv.Itoa(c+1)
}

// TestTableCellRefusals: a merged-away cell and a cell without a text
// body are refused (operation_failed), a cell outside the grid or on an
// object that is not a table is not_found, a malformed cell address is
// invalid_operation, and the table frame itself stays read-only; each
// writes nothing.
func TestTableCellRefusals(t *testing.T) {
	for _, c := range []struct{ at, code, msg string }{
		{"slide1/s3/row:1/cell:2", cli.CodeOperationFailed, "merged"},
		{"slide1/s3/row:3/cell:3", cli.CodeOperationFailed, "merged"},
		{"slide1/s3/row:3/cell:2", cli.CodeOperationFailed, "no text body"},
		{"slide1/s3/row:4/cell:1", cli.CodeNotFound, "no row 4 cell 1"},
		{"slide1/s3/row:1/cell:4", cli.CodeNotFound, "no row 1 cell 4"},
		{"slide1/s2/row:1/cell:1", cli.CodeNotFound, "not a table"},
		{"slide1/s3/row:0/cell:1", cli.CodeInvalidOperation, "count from 1"},
		{"slide1/s3/row:1", cli.CodeInvalidOperation, "row:R/cell:C"},
		{"slide1/s3/row:1/cell:1x", cli.CodeInvalidOperation, "count from 1"},
		{"slide1/s3", cli.CodeOperationFailed, "read-only"},
	} {
		path := pptxtest.Deck(t, pptxtest.MergedTableSlide())
		before := fileBytes(t, path)
		for _, op := range []string{
			`{"op":"text.set","at":"` + c.at + `","html":"<p>x</p>"}`,
			`{"op":"text.replace","at":"` + c.at + `","select":"r","with":"R"}`,
		} {
			_, err := Run(path, []byte(`{"ops":[`+op+`]}`), Options{})
			var ce *cli.Error
			var many cli.Errors
			switch {
			case errors.As(err, &ce):
			case errors.As(err, &many) && len(many) == 1:
				ce = many[0]
			default:
				t.Errorf("%s: %v, want %s", op, err, c.code)
				continue
			}
			if ce.Code != c.code || !strings.Contains(ce.Message, c.msg) {
				t.Errorf("%s: %s %q, want %s with %q", op, ce.Code, ce.Message, c.code, c.msg)
			}
			if !bytes.Equal(fileBytes(t, path), before) {
				t.Errorf("%s: the deck changed", op)
			}
		}
	}
}

// fileBytes returns the bytes of the file at path.
func fileBytes(t *testing.T, path string) []byte {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own temporary deck
	if err != nil {
		t.Fatal(err)
	}
	return b
}
