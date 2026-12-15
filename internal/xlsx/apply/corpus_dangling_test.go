package apply

import (
	"errors"
	"maps"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestDanglingLinkCorpus (ruling C10) deletes each of the first
// deleteCorpusSheets sheets of every corpus workbook, one dry run each,
// and checks the dangling-link hazards against the output: each one's
// detail is found as written in a part of the output (a hyperlink
// location, a relationship target "#detail", a text link or a form
// control formula: grepConfirmed), and resultMismatches finds no hazard
// that does not resolve and no internal cell hyperlink left naming the
// deleted sheet that hazards leave out. It logs how many workbooks and
// deletes report the hazard, and how many deletes leave a reference
// staleRefs (an independent scan) counts as a hyperlink location while
// reporting none (external links' locations, which name a place in the
// other file).
func TestDanglingLinkCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := corpustest.Files(xlsxFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil || len(wb.Sheets) < 2 {
			return
		}
		reported := false
		for i, s := range wb.Sheets {
			if i == deleteCorpusSheets {
				break
			}
			p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"sheet.delete","at":` + q(model.SheetID(s.Name)) + `}]}`))
			if len(errs) > 0 {
				continue // a name no address reaches (TestSheetDeleteCorpus counts these)
			}
			got, err := Run(f.Path, p, Options{DryRun: true})
			if err != nil {
				var e *cli.Error
				if !errors.As(err, &e) || !corpusRefusals[e.Code] {
					t.Errorf("delete %q: %v", s.Name, err)
				}
				continue
			}
			if got.Output == nil {
				continue
			}
			n := 0
			var parts map[string][]byte
			for _, h := range got.Hazards {
				if h.Kind != "dangling-link" {
					continue
				}
				n++
				if parts == nil {
					if parts, err = xlsxtest.Parts(got.Output); err != nil {
						t.Fatal(err)
					}
				}
				if !grepConfirmed(parts, h.Detail) {
					t.Errorf("delete %q: dangling-link %s %q not found in the output", s.Name, h.ID, h.Detail)
				}
				kind := "cell"
				if strings.HasPrefix(h.ID, "sheet:") {
					kind = "sheet"
				}
				(*r)["dangling-link hazards ("+kind+" id)"]++
			}
			if n > 0 {
				(*r)["deletes reporting dangling-link"]++
				reported = true
			}
			if bad := hazardMismatches(t, data, got.Output, got); len(bad) > 0 {
				t.Errorf("delete %q: %q", s.Name, bad)
			}
			if after, _, err := staleRefs(got.Output, s.Name); err == nil && n == 0 {
				for k := range hyperlinkKinds {
					if after[k] > 0 {
						(*r)["deletes leaving "+k+" with no hazard"]++
					}
				}
			}
		}
		if reported {
			(*r)["workbooks reporting dangling-link"]++
			t.Logf("dangling-link reported")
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
		t.Logf("%-70s %d", k, total[k])
	}
}

// grepConfirmed reports whether detail is written in one of parts as
// a hyperlink location, a shape's text link or a form control formula
// (attribute value, XML-escaped), a relationship target "#detail", or a
// legacy control's formula text (">detail<").
func grepConfirmed(parts map[string][]byte, detail string) bool {
	needles := []string{">" + xmlscan.EscapeText(detail) + "<"}
	for _, q := range []byte{'"', '\''} {
		for _, v := range []string{xmlscan.EscapeAttr(detail, q), xmlscan.EscapeAttrMinimal(detail, q)} {
			needles = append(needles, "="+string(q)+v+string(q), "="+string(q)+"#"+v+string(q))
		}
	}
	for _, body := range parts {
		for _, n := range needles {
			if strings.Contains(string(body), n) {
				return true
			}
		}
	}
	return false
}
