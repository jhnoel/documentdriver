package edit

import "testing"

// TestPlanBorder: border rows. The expected borders are the forms the
// corpus's Excel-written styles parts use for four thin edges
// (automatic colour: PerformanceEng.xlsx; rgb: xl8galry.xlsx; Strict
// start and end: calamine strict_iso_paths.xlsx).
func TestPlanBorder(t *testing.T) {
	empty := `<border><left/><right/><top/><bottom/><diagonal/></border>`
	xf := `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>`
	tbl := StyleTable{Borders: []string{empty}, XFs: []string{xf}}
	thin, red, none, bad := "thin", "ff0000", "none", "solid"
	for _, c := range []struct {
		name      string
		tbl       StyleTable
		f         CellFormat
		newBorder string
		newXF     string
		wantErr   bool
	}{
		{"thin, automatic", tbl, CellFormat{Border: &thin},
			`<border><left style="thin"><color indexed="64"/></left><right style="thin"><color indexed="64"/></right><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal/></border>`,
			`<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/>`, false},
		{"thin red", tbl, CellFormat{Border: &thin, BorderColor: &red},
			`<border><left style="thin"><color rgb="FFFF0000"/></left><right style="thin"><color rgb="FFFF0000"/></right><top style="thin"><color rgb="FFFF0000"/></top><bottom style="thin"><color rgb="FFFF0000"/></bottom><diagonal/></border>`,
			`<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/>`, false},
		// A cell with no border already has none: nothing is planned
		// (a no-op writes nothing; was a new xf with applyBorder).
		{"none on no border is a no-op", tbl, CellFormat{Border: &none}, "", "", false},
		{"keeps attributes and diagonal", StyleTable{XFs: []string{xf}, Borders: []string{`<border diagonalUp="1"><left/><right/><top/><bottom/><diagonal style="thin"><color indexed="64"/></diagonal></border>`}},
			CellFormat{Border: &thin},
			`<border diagonalUp="1"><left style="thin"><color indexed="64"/></left><right style="thin"><color indexed="64"/></right><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal style="thin"><color indexed="64"/></diagonal></border>`,
			`<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/>`, false},
		{"strict edges", StyleTable{XFs: []string{xf}, Borders: []string{`<border><start/><end/><top/><bottom/><diagonal/></border>`}},
			CellFormat{Border: &thin},
			`<border><start style="thin"><color indexed="64"/></start><end style="thin"><color indexed="64"/></end><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal/></border>`,
			`<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/>`, false},
		{"no borders yet", StyleTable{XFs: []string{`<xf numFmtId="0" fontId="0" fillId="0" xfId="0"/>`}}, CellFormat{Border: &thin},
			`<border><left style="thin"><color indexed="64"/></left><right style="thin"><color indexed="64"/></right><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal/></border>`,
			`<xf numFmtId="0" fontId="0" fillId="0" xfId="0" borderId="0" applyBorder="1"/>`, false},
		{"Strict part, base names no edge", StyleTable{Strict: true, XFs: []string{xf}, Borders: []string{`<border/>`}},
			CellFormat{Border: &thin},
			`<border><start style="thin"><color indexed="64"/></start><end style="thin"><color indexed="64"/></end><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal/></border>`,
			`<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/>`, false},
		{"Strict part, base names left and right", StyleTable{Strict: true, XFs: []string{xf}, Borders: []string{`<border><left/><right/><top/><bottom/><diagonal/></border>`}},
			CellFormat{Border: &thin},
			`<border><left style="thin"><color indexed="64"/></left><right style="thin"><color indexed="64"/></right><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal/></border>`,
			`<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/>`, false},
		{"bad style", tbl, CellFormat{Border: &bad}, "", "", true},
		{"borderId out of range", StyleTable{XFs: []string{`<xf numFmtId="0" fontId="0" fillId="0" borderId="5" xfId="0"/>`}, Borders: []string{empty}}, CellFormat{Border: &thin}, "", "", true},
	} {
		t.Run(c.name, func(t *testing.T) {
			p, err := PlanFormat(c.tbl, 0, c.f)
			if c.wantErr {
				if err == nil {
					t.Errorf("planned %+v", p)
				}
				return
			}
			if err != nil || p.NewBorder != c.newBorder || p.NewXF != c.newXF {
				t.Errorf("got %+v %v\nwant border %s\nwant xf %s", p, err, c.newBorder, c.newXF)
			}
		})
	}
}
