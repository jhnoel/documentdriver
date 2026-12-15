package apply

import (
	"errors"
	"hash/fnv"
	"maps"
	"net/url"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// tableCorpusSample is how often (one file in n, by the FNV-1a hash of
// its corpus name) a written table is converted by LibreOffice.
const tableCorpusSample = 25

// TestTableCorpus: on every corpus workbook,
//
//   - a workbook with tables runs the table laws (checkTableLaws: every
//     table sent back as one no-op plan; up to two deleted, refused only
//     with a documented code, and added back);
//   - on the first worksheet whose used range's first row holds a cell,
//     a table (header row) is added over the used range: it reads back
//     with that range, only its parts change (tableUntouched), the
//     output passes the integrity gate (Run's), and an add and a delete
//     of it in one plan write nothing; or it is refused with a
//     documented code, counted by reason;
//   - with LibreOffice (DD_SOFFICE or soffice), one written workbook in
//     tableCorpusSample is converted to xlsx again (a render check, not
//     a validity check), and the conversion must hold a table at the
//     same range.
//
// It logs the counts.
func TestTableCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	bin := soffice.Find(os.Getenv("DD_SOFFICE"), "soffice", soffice.DefaultPaths...)
	files := corpustest.Files(xlsxFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil || len(wb.Sheets) == 0 {
			(*r)["no summary"]++
			return
		}
		if len(wb.Tables) > 0 {
			var rep tableReport
			checkTableLaws(t, f.Path, nil, 2, &rep)
			(*r)["laws: tables"] += rep.Targets
			(*r)["laws: identity plans"] += rep.Identity
			(*r)["laws: deleted and added back"] += rep.DeletedBack
			(*r)["laws: delete refused"] += rep.DeleteRefused
			(*r)["laws: added back without their style"] += rep.StyleGap
			(*r)["laws: headerless added back with Column1..n"] += rep.Renamed
		}
		at := ""
		for _, s := range wb.Sheets {
			c, err := read.Cells(data, read.CellsRequest{Sheet: model.SheetID(s.Name), Limit: 1}, read.Options{})
			if err != nil || c.UsedRange == "" {
				continue
			}
			ref, err := model.ParseRef(c.UsedRange)
			if err != nil || ref.Kind != model.RefRange {
				continue
			}
			r1, c1, _, c2 := ref.Range.Bounds()
			row, err := read.Cells(data, read.CellsRequest{Range: model.Area(s.Name, r1, c1, r1, c2), Limit: 1}, read.Options{})
			if err == nil && row.Cells != nil && row.Cells.Len() > 0 {
				at = c.UsedRange
				break
			}
		}
		if at == "" {
			(*r)["add: no worksheet with a first row"]++
			return
		}
		name := "DDTable"
		for slices.ContainsFunc(wb.Tables, func(e read.TableEntry) bool { return strings.EqualFold(e.Name, name) }) {
			name += "x"
		}
		a := ops.AtRange(at)
		if a.R1 == a.R2 {
			(*r)["add: one row (a header row needs a data row)"]++
			return
		}
		add := &ops.TableAdd{At: a, Name: name}
		out := filepath.Join(t.TempDir(), "add.xlsx")
		got, err := lawRun(f.Path, out, add)
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("add at %s: %v", at, err)
				(*r)["add BUG"]++
				return
			}
			t.Logf("add refused: %s: %s (%s)", e.Code, e.Message, e.Detail)
			(*r)["add "+e.Code+": "+tableRefusalReason(e)]++
			return
		}
		(*r)["add ok"]++
		tables, err := lawTables(out)
		if err != nil {
			t.Fatal(err)
		}
		i := slices.IndexFunc(tables, func(lt lawTable) bool { return lt.entry.Name == name })
		if i < 0 || tables[i].entry.Ref != at {
			t.Errorf("add at %s reads back %+v", at, tables)
			return
		}
		tableUntouched(t, f.Path, out, tables[i].sheetPart, tables[i].tablePart, got.Parts)
		pair := filepath.Join(t.TempDir(), "pair.xlsx")
		if res, err := lawRun(f.Path, pair, add, &ops.TableDelete{At: ops.AtTable(model.TableID(name))}); err != nil || res.Saved != "" {
			t.Errorf("add then delete: %v, wrote %v", err, res)
		} else {
			(*r)["add then delete: no write"]++
		}
		h := fnv.New32a()
		h.Write([]byte(f.Name)) //nolint:errcheck,gosec // hash writes do not fail
		if bin == "" || h.Sum32()%tableCorpusSample != 0 {
			return
		}
		(*r)["libreoffice: "+tableLibreOffice(t, bin, out, at)]++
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
	if total["add ok"] == 0 || total["laws: identity plans"] == 0 {
		t.Error("the corpus exercised no table")
	}
	if total["libreoffice: range differs"]+total["libreoffice: no table"] > 0 {
		t.Error("LibreOffice lost a table range (see the subtests' logs)")
	}
}

// tableRefusalReason is a refusal's kind for the tally: its message
// with the cell, range or table it names left out.
func tableRefusalReason(e *cli.Error) string {
	m := e.Message
	for _, k := range []string{"is empty", "holds empty text", "holds a number", "holds a formula", "holds a boolean", "holds an error", "holds a date", "repeats the column name",
		"overlaps the table", "overlaps merged cells", "overlaps the sheet's filter", "overlaps a pivot table", "overlaps an array formula", "overlaps a data table", "Strict"} {
		if strings.Contains(m, k) {
			if strings.HasPrefix(m, "the header cell") {
				return "header cell " + k
			}
			return k
		}
	}
	return classify(e)
}

// tableLibreOffice converts out with LibreOffice and reports whether the
// result has a table at at ("ok", "no table", "range differs") or the
// conversion failed.
func tableLibreOffice(t *testing.T, bin, out, at string) string {
	t.Helper()
	dir := t.TempDir()
	profile := (&url.URL{Scheme: "file", Path: filepath.ToSlash(filepath.Join(dir, "profile"))}).String()
	conv := filepath.Join(dir, "conv")
	if b, err := soffice.Run(2*time.Minute, "", bin, "-env:UserInstallation="+profile, "--headless", "--norestore", "--nologo",
		"--nodefault", "--nolockcheck", "--convert-to", "xlsx", "--outdir", conv, out); err != nil {
		t.Logf("soffice: %v: %s", err, b)
		return "conversion failed"
	}
	data, err := os.ReadFile(filepath.Join(conv, filepath.Base(out))) //nolint:gosec // test output
	if err != nil {
		t.Logf("soffice wrote nothing: %v", err)
		return "conversion failed"
	}
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		t.Logf("LibreOffice's output does not read: %v", err)
		return "conversion failed"
	}
	if len(wb.Tables) == 0 {
		t.Logf("LibreOffice's output has no table (wanted %s)", at)
		return "no table"
	}
	for _, e := range wb.Tables {
		if e.Ref == at {
			return "ok"
		}
	}
	t.Logf("LibreOffice's tables %+v, wanted %s", wb.Tables, at)
	return "range differs"
}
