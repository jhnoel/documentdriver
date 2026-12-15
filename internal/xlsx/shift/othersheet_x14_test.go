package shift

import (
	"errors"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// x14CF is an extension list with an x14 conditional format of cells
// A1:A3 and C1 whose formula is f.
func x14CF(f string) string {
	return `<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
		`<x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">` +
		`<x14:cfRule type="cellIs" priority="1" operator="equal" id="{4A026DE0-8B05-4F95-83DB-C0095C3C7D2F}"><xm:f>` + f + `</xm:f>` +
		`<x14:dxf><fill><patternFill><bgColor theme="4"/></patternFill></fill></x14:dxf></x14:cfRule><xm:sqref>A1:A3 C1</xm:sqref>` +
		`</x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>`
}

// x14Sparkline is an extension list with one sparkline group of two
// sparklines, at E1 from f1 and at E2 from f2.
func x14Sparkline(f1, f2 string) string {
	return `<extLst><ext uri="{05C60535-1F16-4fd2-B633-F4F36F0B64E0}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
		`<x14:sparklineGroups xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:sparklineGroup displayEmptyCellsAs="gap"><x14:colorSeries theme="4"/>` +
		`<x14:sparklines><x14:sparkline><xm:f>` + f1 + `</xm:f><xm:sqref>E1</xm:sqref></x14:sparkline>` +
		`<x14:sparkline><xm:f>` + f2 + `</xm:f><xm:sqref>E2</xm:sqref></x14:sparkline></x14:sparklines>` +
		`</x14:sparklineGroup></x14:sparklineGroups></ext></extLst>`
}

// TestApplyOtherSheetX14 (ruling C9): a shift rewrites the x14 formulas
// (extension list xm:f) of another sheet as it rewrites that sheet's
// conditional formatting and validation formulas: their ranges stay,
// formulas_adjusted counts them, the sheet's part is written, and a
// reference a delete removes becomes #REF! with a ref-error hazard
// naming the block's first area. Insert then delete restores the text.
// (This test refused every such shift before C9.)
func TestApplyOtherSheetX14(t *testing.T) {
	cases := []struct {
		name, ext, want string
		e               formula.Edit
		adjusted        int
		refs            []string
	}{
		{"cf row insert", x14CF("Other!$A$5"), x14CF("Other!$A$6"), formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 2, Count: 1}, 1, nil},
		{"cf row delete", x14CF("Other!$A$5"), x14CF("Other!#REF!"), formula.Edit{Sheet: "Other", Kind: formula.DeleteRows, At: 5, Count: 1}, 1, []string{"Data!A1:A3"}},
		{"cf after the references", x14CF("Other!$A$5"), x14CF("Other!$A$5"), formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 6, Count: 1}, 0, nil},
		{"list validation", x14List, strings.Replace(x14List, "Other!$A$1:$A$3", "Other!$A$2:$A$4", 1), formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 1, Count: 1}, 1, nil},
		{"sparklines column delete", x14Sparkline("Other!A1:C1", "Other!B2"), x14Sparkline("Other!A1:B1", "Other!#REF!"), formula.Edit{Sheet: "Other", Kind: formula.DeleteCols, At: 2, Count: 1}, 2, []string{"Data!E2"}},
		{"quoted sheet name", x14CF("'Other'!$A$5+1"), x14CF("'Other'!$A$7+1"), formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 1, Count: 2}, 1, nil},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			ws := xrefWorkspace(t, "", c.ext)
			rep, err := Apply(ws, c.e)
			if err != nil {
				t.Fatal(err)
			}
			if got := element(t, ws, "Data", "extLst"); got != c.want {
				t.Errorf("extLst:\n got %s\nwant %s", got, c.want)
			}
			if rep.Adjusted["Data"] != c.adjusted {
				t.Errorf("Adjusted = %v, want Data %d", rep.Adjusted, c.adjusted)
			}
			if !slices.Equal(rep.RefErrors, c.refs) {
				t.Errorf("RefErrors = %q, want %q", rep.RefErrors, c.refs)
			}
			touched := slices.Contains(ws.Touched(), "/xl/worksheets/sheet1.xml")
			if touched != (c.adjusted > 0) {
				t.Errorf("Data's part written %v, want %v: %v", touched, c.adjusted > 0, ws.Touched())
			}
			if c.e.Kind == formula.InsertRows {
				if _, err := Apply(ws, c.e.Inverse()); err != nil {
					t.Fatal(err)
				}
				if got := element(t, ws, "Data", "extLst"); got != c.ext {
					t.Errorf("insert then delete:\n got %s\nwant %s", got, c.ext)
				}
			}
		})
	}
}

// TestApplyX14Refusals (rulings C9, C2): an x14 formula on the edited
// sheet that the shift would move is still refused (*Refused: its
// xm:sqref would have to move too); an x14 formula on another sheet that
// names the edited sheet and does not lex is unreadable_target. Neither
// writes anything.
func TestApplyX14Refusals(t *testing.T) {
	own := strings.Replace(x14List, "Other!$A$1:$A$3", "$C$5:$C$9", 1)
	ws := xrefWorkspace(t, "", own)
	_, err := Apply(ws, formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 4, Count: 1})
	var r *Refused
	if !errors.As(err, &r) {
		t.Errorf("own x14: Apply = %v, want *Refused", err)
	}
	if len(ws.Touched()) != 0 {
		t.Errorf("refusal wrote: %v", ws.Touched())
	}
	ws = xrefWorkspace(t, "", x14CF("Other!$A$5&amp;?"))
	_, err = Apply(ws, formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 2, Count: 1})
	var u *edit.Unreadable
	if !errors.As(err, &u) || u.Target != "sheet:Data" || !strings.Contains(u.Detail, "Other!$A$5&?") {
		t.Errorf("unlexed x14: Apply = %v, want *edit.Unreadable naming the formula", err)
	}
	if len(ws.Touched()) != 0 {
		t.Errorf("refusal wrote: %v", ws.Touched())
	}
}

// FuzzOtherExtLst: OtherExtLst never panics on an extension list, and
// when it rewrites one the output is well formed and an insert then its
// inverse delete gives the input back (up to the spelling of
// references) when nothing gained #REF!.
func FuzzOtherExtLst(f *testing.F) {
	f.Add(x14CF("Other!$A$5"), 2, false)
	f.Add(x14Sparkline("Other!A1:C1", "Other!B2"), 1, true)
	f.Add(x14List, 1, false)
	f.Fuzz(func(t *testing.T, xml string, at int, cols bool) {
		e := formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: at, Count: 1}
		if cols {
			e.Kind = formula.InsertCols
		}
		if tree.Check([]byte(xml)) != nil {
			return
		}
		sh := formula.Sheets{Own: "Data", Order: []string{"Data", "Other"}}
		out, st, err := OtherExtLst(xml, sh, e)
		if err != nil || out == xml || len(st.RefErrors) > 0 {
			return
		}
		if err := tree.Check([]byte(out)); err != nil {
			t.Fatalf("output not well formed: %v\n%s", err, out)
		}
		back, _, err := OtherExtLst(out, sh, e.Inverse())
		if err == nil && !strings.EqualFold(refSpelling(back), refSpelling(xml)) && strings.Count(back, "&") == strings.Count(xml, "&") && !strings.Contains(xml, "CDATA") {
			t.Fatalf("insert then delete:\n%s\n%s", xml, back)
		}
	})
}
