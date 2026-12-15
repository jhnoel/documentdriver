package apply

import (
	"bytes"
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strconv"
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

// readdSweepName is the name TestReaddSweepCorpus renames each sheet to
// and back from: it needs quotes in a reference.
const readdSweepName = "DD readd q"

// readdSweepNames is how many defined names of one workbook the sweep
// deletes and makes again (the first, in read's order).
const readdSweepNames = 25

// TestReaddSweepCorpus runs three net-nothing plans over every
// workbook of XLSX_CORPUS (rulings R2) through ParsePlan and Run with
// the real gate: every sheet renamed to readdSweepName and back, every
// table deleted and made again (at read's range, under its name, with
// its part's header setting and style) and up to readdSweepNames defined
// names deleted and made again (read's name, scope and refers_to). A
// plan that writes must leave something read shows differently (the
// workbook summary or a sheet's cells, compared as JSON): one that
// writes while read shows the input fails. Refusals must be contract
// codes. It logs the outcomes by kind: "nothing written", "read
// differs" (with why where the sweep can tell: the rename respells a
// reference, a hidden name name.add cannot make, a totals row table.add
// cannot make), "wrote, read the same" for what read cannot show (a
// totals row, a table without a style; and, pre-existing in the
// rename, quotes a reference to the sheet did not need, dropped) and
// the refusals.
func TestReaddSweepCorpus(t *testing.T) {
	dir := os.Getenv("XLSX_CORPUS")
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	res := corpustest.Run(t, corpustest.Files(xlsxFiles(dir), dir), func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil {
			(*r)["no summary"]++
			return
		}
		sw := &readdSweep{t: t, path: f.Path, data: data, r: *r}
		for _, s := range wb.Sheets {
			if strings.EqualFold(s.Name, readdSweepName) {
				continue
			}
			sw.renamed = s.Name
			sw.run("rename", sheetRenameOp(s.Name, readdSweepName)+`,`+sheetRenameOp(readdSweepName, s.Name))
		}
		for _, tb := range wb.Tables {
			sw.table(tb)
		}
		for i, n := range wb.Names {
			if i == readdSweepNames {
				(*r)["names: past the cap, not swept"] += len(wb.Names) - i
				break
			}
			sw.name(n)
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
		t.Logf("%-90s %d", k, total[k])
	}
}

// readdSweep is one workbook of TestReaddSweepCorpus: its path and
// bytes, and the outcome counts.
type readdSweep struct {
	t    *testing.T
	path string
	data []byte
	r    map[string]int
	// shown is read's view of the input, made on first use.
	shown string
	// renamed is the sheet the rename plan renames.
	renamed string
}

// sheetRenameOp is a sheet.rename op from one name to another, as JSON.
func sheetRenameOp(from, to string) string {
	return `{"op":"sheet.rename","at":` + q(model.SheetID(from)) + `,"name":` + q(to) + `}`
}

// table deletes table tb and makes it again with its part's header
// setting and style.
func (sw *readdSweep) table(tb read.TableEntry) {
	header, style, totals := tablePartFacts(sw.data, tb.Name)
	op := `{"op":"table.add","at":` + q(tb.Ref) + `,"name":` + q(tb.Name) + `,"header":` + header
	if style != "" {
		op += `,"style":` + q(style)
	}
	// What table.add cannot make, which read does not show either: the
	// plan makes a table the input did not have (no revival), and it is
	// written while read shows the input.
	why := ""
	switch {
	case totals:
		why = unseen + "totals row"
	case style == "":
		why = unseen + "no style"
	case header == "false" && !defaultColumns(tb.Columns):
		why = "column names table.add cannot choose (no header row)"
	}
	sw.runWhy("table", `{"op":"table.delete","at":`+q(model.TableID(tb.Name))+`},`+op+`}`, why)
}

// name deletes defined name n and makes it again in its scope.
func (sw *readdSweep) name(n read.NameEntry) {
	if n.Scope == "" {
		sw.r["names: invalid scope, not swept"]++
		return
	}
	sheet := strings.TrimPrefix(n.Scope, "sheet:")
	if n.Scope == "workbook" {
		sheet = ""
	}
	add := `{"op":"name.add","name":` + q(n.Name) + `,"refers_to":` + q(n.RefersTo)
	if sheet != "" {
		add += `,"scope":` + q(n.Scope)
	}
	why := ""
	if n.Hidden {
		why = "hidden"
	}
	sw.runWhy("name", `{"op":"name.delete","at":`+q(model.NameID(sheet, n.Name))+`},`+add+`}`, why)
}

// unseen starts a why that read cannot show: a table part's totals row
// or its missing style, which table.add cannot make.
const unseen = "read cannot show: "

// run is runWhy with no known reason for a difference.
func (sw *readdSweep) run(kind, ops string) { sw.runWhy(kind, ops, "") }

// runWhy applies the plan of ops to the workbook and counts the
// outcome under kind; why is what the sweep knows read will show
// differently ("" for nothing).
func (sw *readdSweep) runWhy(kind, opsJSON, why string) {
	t := sw.t
	t.Helper()
	sw.r[kind+": plans"]++
	p, errs := ops.ParsePlan([]byte(`{"ops":[` + opsJSON + `]}`))
	if len(errs) > 0 {
		sw.r[kind+": plan refused "+errs[0].Code]++
		return
	}
	out := filepath.Join(t.TempDir(), "out.xlsx")
	got, err := Run(sw.path, p, Options{Out: out})
	if err != nil {
		var e *cli.Error
		if !errors.As(err, &e) || !corpusRefusals[e.Code] {
			t.Errorf("%s %s: %v", kind, opsJSON, err)
			sw.r["BUG"]++
			return
		}
		sw.r[kind+": refused "+e.Code+": "+classify(e)]++
		return
	}
	if got.Saved == "" && len(got.Parts) == 0 {
		sw.r[kind+": nothing written"]++
		if staleOf(got) {
			t.Errorf("%s %s: nothing written, stale-values reported", kind, opsJSON)
		}
		return
	}
	written, err := os.ReadFile(out) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	if sw.shown == "" {
		sw.shown = readAll(t, sw.data)
	}
	if readAll(t, written) == sw.shown {
		if strings.HasPrefix(why, unseen) {
			sw.r[kind+": wrote, read the same ("+why+")"]++
			return
		}
		if kind == "rename" && quotesOnly(t, sw.data, written, got.Parts, sw.renamed) {
			// Pre-existing: the rename writes a reference the input quoted
			// by choice ('Sheet2'!B5) without the quotes, through a name
			// that needs them; read does not show the quotes.
			sw.r[kind+": wrote, read the same (quotes the name does not need dropped)"]++
			return
		}
		t.Errorf("%s %s: read shows the input, but it wrote %v", kind, opsJSON, got.Parts)
		sw.r["BUG "+kind+": wrote, read the same"]++
		return
	}
	if why == "" && kind == "rename" {
		why = "a reference respelt"
	}
	if why == "" {
		why = "unexplained"
		t.Logf("%s %s: read differs for a reason the sweep does not know; parts %v", kind, opsJSON, got.Parts)
	}
	sw.r[kind+": read differs ("+why+")"]++
}

// readAll is read's view of a package at its fullest: the workbook
// summary and every sheet's cells (formulas, values and formats), as
// JSON without the base hash.
func readAll(t *testing.T, data []byte) string {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		return "error: " + err.Error()
	}
	wb.Base = ""
	b, err := cli.Marshal(wb)
	if err != nil {
		t.Fatal(err)
	}
	var all bytes.Buffer
	all.Write(b)
	for _, s := range wb.Sheets {
		c, err := read.Cells(data, read.CellsRequest{Sheet: model.SheetID(s.Name), Styles: true}, read.Options{})
		if err != nil {
			all.WriteString("\n" + s.Name + " error: " + err.Error())
			continue
		}
		c.Base = ""
		b, err := cli.Marshal(c)
		if err != nil {
			t.Fatal(err)
		}
		all.WriteString("\n")
		all.Write(b)
	}
	return all.String()
}

// tablePartFacts returns, for the table named name in the package
// data, table.add's header setting ("true" or "false"), its
// tableStyleInfo@name ("" for none) and whether it has a totals row.
func tablePartFacts(data []byte, name string) (header, style string, totals bool) {
	header = "true"
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		return header, "", false
	}
	for _, p := range slices.Sorted(maps.Keys(parts)) {
		if !strings.HasPrefix(p, "xl/tables/") || !strings.HasSuffix(p, ".xml") {
			continue
		}
		src := string(parts[p])
		attrs := map[string]string{}
		for i := 0; i < len(src); {
			tok, err := xmlscan.Next(src, i)
			if err != nil {
				break
			}
			i = tok.End
			if !tok.IsElement() {
				continue
			}
			switch tok.Local(src) {
			case "table":
				for a := range xmlscan.Attrs(src, tok) {
					attrs[a.Name(src)] = a.Value(src)
				}
			case "tableStyleInfo":
				for a := range xmlscan.Attrs(src, tok) {
					if a.Name(src) == "name" {
						attrs["style"] = a.Value(src)
					}
				}
			}
		}
		dn := attrs["displayName"]
		if dn == "" {
			dn = attrs["name"]
		}
		if dn != name {
			continue
		}
		if attrs["headerRowCount"] == "0" {
			header = "false"
		}
		return header, attrs["style"], attrs["totalsRowCount"] != "" && attrs["totalsRowCount"] != "0"
	}
	return header, "", false
}

// quotesOnly reports whether every part of parts differs between the
// packages in and out only in references to sheet name written in
// quotes it does not need ('Sheet2'! in, Sheet2! out).
func quotesOnly(t *testing.T, in, out []byte, parts []string, name string) bool {
	t.Helper()
	a, err := xlsxtest.Parts(in)
	if err != nil {
		t.Fatal(err)
	}
	b, err := xlsxtest.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range parts {
		k := strings.TrimPrefix(p, "/")
		if strings.ReplaceAll(string(a[k]), "'"+name+"'!", name+"!") != string(b[k]) {
			return false
		}
	}
	return true
}

// defaultColumns reports whether cols are the names table.add gives a
// table without a header row: Column1, Column2, and so on.
func defaultColumns(cols []string) bool {
	for i, c := range cols {
		if c != "Column"+strconv.Itoa(i+1) {
			return false
		}
	}
	return true
}
