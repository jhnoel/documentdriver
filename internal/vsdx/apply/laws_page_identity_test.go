package apply

import (
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// shownPageSizeSuite is the page size suite with each value as read
// shows it in points (two decimals, geom.FormatNum), not the stored
// inches: read's output sent back must be a no-op (hunt finding 7).
func shownPageSizeSuite() *laws.Suite[[2]float64] {
	s := pageSizeSuite()
	s.Name = "page-size-shown"
	stored := s.Read
	s.Read = func(path string) ([]laws.Value[[2]float64], error) {
		vals, err := stored(path)
		if err != nil {
			return nil, err
		}
		for i := range vals {
			for j := range vals[i].V {
				f, err := strconv.ParseFloat(geom.FormatNum(vals[i].V[j]), 64)
				if err != nil {
					return nil, err
				}
				vals[i].V[j] = f
			}
		}
		return vals, nil
	}
	return s
}

// TestLawsPageIdentityShown runs the page name and shown page size
// suites on V1 patched to a localized A4 page (NameU Page-1, Name
// "ページ - 1", PageWidth 8.26771653543307 in, PageHeight
// 11.69291338582677 in, as the corpus's metric pages store them).
// Identity is a no-op: page.rename with read's name keeps NameU, and
// page.set with read's rounded size moves nothing (hunt finding 7).
// A varied value still reads back.
func TestLawsPageIdentityShown(t *testing.T) {
	const sheetHead = " ViewScale='-1' ViewCenterX='4.25' ViewCenterY='5.5'><PageSheet LineStyle='0' FillStyle='0' TextStyle='0'>"
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/pages.xml": {
			"NameU='Page-1' Name='Page-1'" + sheetHead + "<Cell N='PageWidth' V='8.5'/><Cell N='PageHeight' V='11'/>",
			"NameU='Page-1' Name='ページ - 1'" + sheetHead + "<Cell N='PageWidth' V='8.26771653543307'/><Cell N='PageHeight' V='11.69291338582677'/>",
		},
	})
	for i, s := range []*laws.Suite[[2]float64]{shownPageSizeSuite()} {
		var rep laws.Report
		s.Check(t, src, uint64(61+i), &rep)
		if rep.InverseOK == 0 {
			t.Errorf("%s: %s, want a varied size read back", s.Name, rep.String())
		}
		t.Logf("%s: %s", s.Name, rep.String())
	}
	var rep laws.Report
	pageNameSuite().Check(t, src, 63, &rep)
	if rep.InverseOK == 0 {
		t.Errorf("page-name: %s, want a varied name read back", rep.String())
	}
	t.Logf("page-name: %s", rep.String())
}

// TestPageSizeIdentityPrintDiffers checks that read's size sent back
// alone on a page whose print orientation differs from its size's
// (V1 portrait with PrintPageOrientation 2, as apache-poi 60489.vsdx
// and vsdx-js BasicShapes.vsdx store) writes nothing: it used to store
// the size's print orientation.
func TestPageSizeIdentityPrintDiffers(t *testing.T) {
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/pages.xml": {"<Cell N='PageHeight' V='11'/>", "<Cell N='PageHeight' V='11'/><Cell N='PrintPageOrientation' V='2'/>"},
	})
	p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"page.set","at":"page0","size":[612,792]}]}`))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	res, err := Run(src, p, Options{DryRun: true})
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Parts) != 0 || len(res.Changed) != 0 {
		t.Errorf("parts %v changed %s, want a no-op", res.Parts, res.Changed)
	}
}
