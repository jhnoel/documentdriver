package read

import (
	"fmt"
	"reflect"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// TestEntryInNotes: the values and formulas views show and note what
// entry gives, for every fixture of the conversions.
func TestEntryInNotes(t *testing.T) {
	for _, f := range []fx{valuesBook(), formulasBook(), spillBook(), reusedSIBook(), bombBook(model.MaxText+1, 20, 2), bombBook(5, 20, 2)} {
		input := f.zip(t)
		for _, view := range []model.View{model.ViewValues, model.ViewFormulas} {
			read := func(in bool) (out []string, notes []model.Note) {
				b, err := openBook(input, Options{})
				if err != nil {
					t.Fatal(err)
				}
				defer b.Close()
				src, err := b.SheetText(&b.Sheets[0])
				if err != nil {
					t.Fatal(err)
				}
				c := newConverter(b, b.Sheets[0].Name)
				_, err = sheet.Scan(src, sheet.ScanOptions{From: 1, To: 1 << 20, Row: func(r *sheet.Row) error {
					c.ix = r.Index
					for i := range r.Cells {
						rc := &r.Cells[i]
						entry := c.entry
						if in {
							entry = func(rc *sheet.RawCell) (model.Entry, bool) { return c.entryIn(rc, view) }
						}
						if e, ok := entry(rc); ok && e.Shown(view) {
							out = append(out, fmt.Sprintf("%d:%d %+v", rc.Row, rc.Col, e))
						}
					}
					return nil
				}})
				if err != nil {
					t.Fatal(err)
				}
				return out, b.Notes.List()
			}
			want, wantNotes := read(false)
			got, gotNotes := read(true)
			if !reflect.DeepEqual(got, want) || !reflect.DeepEqual(gotNotes, wantNotes) {
				t.Errorf("%s %s: %q %+v, want %q %+v", f.sheets[0].name, view, got, gotNotes, want, wantNotes)
			}
		}
	}
}

// TestHiddenWork: a formulas read looks at a shared string once when no
// cell shows it, and a values read writes out at most maxHidden bytes of
// long shared formulas that have no value.
func TestHiddenWork(t *testing.T) {
	b, err := openBook(fx{sst: []string{"<t>abc</t>"}, sheets: []fxSheet{{name: "S"}}}.zip(t), Options{})
	if err != nil {
		t.Fatal(err)
	}
	defer b.Close()
	c := newConverter(b, "S")
	rc := sheet.RawCell{Row: 1, Col: 1, T: "s", V: "0", HasV: true, SOK: true}
	if e, _ := c.entryIn(&rc, model.ViewFormulas); e.Value.Text != "abc" {
		t.Errorf("first cell %+v", e)
	}
	if e, _ := c.entryIn(&rc, model.ViewFormulas); e.Value.Kind != model.None {
		t.Errorf("second cell %+v", e)
	}
	rc.F = sheet.Formula{Present: true, Text: "A2"}
	if e, _ := c.entryIn(&rc, model.ViewFormulas); e.Value.Text != "abc" || e.Formula != "=A2" {
		t.Errorf("shown cell %+v", e)
	}

	master := strings.Repeat("A1+", 1000) + "1"
	_, err = sheet.Scan(`<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="B1"><f t="shared" si="0">`+master+`</f></c></row><row r="2"><c r="B2"><f t="shared" si="0"/></c></row></sheetData></worksheet>`,
		sheet.ScanOptions{From: 1, To: 2, Row: func(r *sheet.Row) error {
			c.ix = r.Index
			if r.Num == 2 {
				c.hidden = maxHidden - 3*len(master)
			}
			for range 10 * (r.Num - 1) {
				c.entryIn(&r.Cells[0], model.ViewValues)
			}
			return nil
		}})
	if err != nil {
		t.Fatal(err)
	}
	if c.hidden < maxHidden || c.hidden > maxHidden+len(master) {
		t.Errorf("%d bytes written out, want about %d", c.hidden, maxHidden)
	}
}
