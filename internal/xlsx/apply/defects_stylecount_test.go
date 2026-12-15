package apply

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// nsMC is the markup compatibility namespace, for the fixtures below.
const nsMC = "http://schemas.openxmlformats.org/markup-compatibility/2006"

// altStyles is a styles part whose cellXfs holds an mc:AlternateContent
// as its entry 1, the shape a Haansoft (Hancom) writer leaves
// (apache-poi style-alternate-content.xlsx): a Choice needing a vendor
// namespace and a Fallback with the plain xf. Entry 2 is a date (14);
// cellXfs count is 3, each AlternateContent one entry.
func altStyles() string {
	return `<styleSheet xmlns="` + xlsxtest.NSMain + `" xmlns:mc="` + nsMC + `">` +
		`<fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts>` +
		`<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>` +
		`<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>` +
		`<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>` +
		`<cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>` +
		`<mc:AlternateContent><mc:Choice xmlns:hs="urn:test:hs" Requires="hs"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1" hs:applyExtension="1"><alignment horizontal="center"/></xf></mc:Choice>` +
		`<mc:Fallback><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1"><alignment horizontal="center"/></xf></mc:Fallback></mc:AlternateContent>` +
		`<xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs>` +
		`<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>`
}

// cellXfsOf returns the output's cellXfs count attribute and its number
// of child elements (each AlternateContent one).
func cellXfsOf(t *testing.T, data []byte) (string, int) {
	t.Helper()
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	s := string(parts["xl/styles.xml"])
	i, j := strings.Index(s, "<cellXfs"), strings.Index(s, "</cellXfs>")
	if i < 0 || j < i {
		t.Fatalf("no cellXfs in %s", s)
	}
	body := s[i:j]
	count := regexp.MustCompile(`^<cellXfs count="(\d+)"`).FindStringSubmatch(body)
	if count == nil {
		t.Fatalf("cellXfs has no count: %s", body)
	}
	inner := body[strings.Index(body, ">")+1:]
	inner = regexp.MustCompile(`(?s)<mc:AlternateContent>.*?</mc:AlternateContent>`).ReplaceAllString(inner, "<entry/>")
	inner = regexp.MustCompile(`(?s)<xf\b[^>]*/>|<xf\b.*?</xf>`).ReplaceAllString(inner, "<entry/>")
	return count[1], strings.Count(inner, "<entry/>")
}

// TestStylesAlternateContentEntries: an mc:AlternateContent in cellXfs
// is one entry (its Fallback's xf), so cell style indexes after it keep
// their meaning in read, and a date cell.set appends its xf at the
// right index, and a bold format based on the AlternateContent entry
// copies its Fallback xf, with cellXfs count the number of entries. Before, the
// AlternateContent was skipped: read showed entry 2's date on the cell
// of entry 1, and the write gave the new cell the index of the wrong
// entry while setting count to the plain xfs only (invalid_output
// "cellXfs count 3, 4 children" on the corpus file).
func TestStylesAlternateContentEntries(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := brokenStylesBook(altStyles())
		book.Sheets[0].Rows = `<row r="3"><c r="A3" s="1"><v>45352</v></c><c r="B3" s="2"><v>45352</v></c></row>`
		in, err := book.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		data, err := os.ReadFile(in) //nolint:gosec // test input
		if err != nil {
			t.Fatal(err)
		}
		const before = `{"A3":45352,"B3":{"date":"2024-03-01"}}`
		if got := cellsOf(t, data, "Sheet1!A3:B3", model.ViewValues); got != before {
			t.Errorf("read before the write:\n got %s\nwant %s", got, before)
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(
			&ops.CellSet{At: ops.AtCell("Sheet1!C3"), Value: ops.DateOf("2024-03-02")},
			&ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), Bold: ops.Ptr(true)},
		), Options{Out: out}); err != nil {
			t.Fatalf("date cell.set and bold: %v", err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		const after = `{"A3":45352,"B3":{"date":"2024-03-01"},"C3":{"date":"2024-03-02"}}`
		if got := cellsOf(t, written, "Sheet1!A3:C3", model.ViewValues); got != after {
			t.Errorf("read after the write:\n got %s\nwant %s", got, after)
		}
		res, err := read.Cells(written, read.CellsRequest{Range: "Sheet1!A3:C3", Styles: true}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		styles, err := cli.Marshal(res.Styles)
		if err != nil {
			t.Fatal(err)
		}
		const wantStyles = `[{"at":"Sheet1!A3","bold":true,"align":"center"},{"at":"Sheet1!B3:C3","number_format":"mm-dd-yy"}]`
		if string(styles) != wantStyles {
			t.Errorf("styles after the write:\n got %s\nwant %s", styles, wantStyles)
		}
		if count, n := cellXfsOf(t, written); count != strconv.Itoa(n) || n != 4 {
			t.Errorf("cellXfs count %s, %d entries; want 4 and 4 (one xf appended for bold)", count, n)
		}
	})
}

// countedStyles is a styles part with two entries in every
// count-bearing list and the count attribute of list off as off says
// ("-" drops it); the others are right. Cell A3 (s 1) is a date.
func countedStyles(list, off string) string {
	var b strings.Builder
	b.WriteString(`<styleSheet xmlns="` + xlsxtest.NSMain + `">`)
	for _, l := range countedLists {
		count := ` count="2"`
		if l.name == list {
			count = ` count="` + off + `"`
			if off == "-" {
				count = ""
			}
		}
		b.WriteString(`<` + l.name + count + `>` + l.entries + `</` + l.name + `>`)
	}
	b.WriteString(`</styleSheet>`)
	return b.String()
}

// countedLists are the count-bearing lists of a styles part, in
// CT_Stylesheet order, each with two entries.
var countedLists = []struct{ name, member, entries string }{
	{"numFmts", "numFmt", `<numFmt numFmtId="164" formatCode="0.0"/><numFmt numFmtId="165" formatCode="0.00"/>`},
	{"fonts", "font", `<font><sz val="11"/><name val="Calibri"/></font><font><i/><sz val="11"/><name val="Calibri"/></font>`},
	{"fills", "fill", `<fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>`},
	{"borders", "border", `<border><left/><right/><top/><bottom/><diagonal/></border><border><left style="thick"/><right/><top/><bottom/><diagonal/></border>`},
	{"cellStyleXfs", "xf", `<xf numFmtId="0" fontId="0" fillId="0" borderId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0"/>`},
	{"cellXfs", "xf", `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>`},
	{"cellStyles", "cellStyle", `<cellStyle name="Normal" xfId="0" builtinId="0"/><cellStyle name="Other" xfId="1"/>`},
	{"dxfs", "dxf", `<dxf><font><b/></font></dxf><dxf><font><i/></font></dxf>`},
}

// listCounts returns each count-bearing list's count attribute ("-" when
// it has none) and its number of entries, in the styles part of data.
func listCounts(t *testing.T, data []byte) (attrs map[string]string, entries map[string]int) {
	t.Helper()
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	doc, err := tree.Parse(parts["xl/styles.xml"])
	if err != nil {
		t.Fatal(err)
	}
	attrs, entries = map[string]string{}, map[string]int{}
	for _, l := range countedLists {
		c := sml.MainChild(doc.Root(), l.name)
		if c == nil {
			t.Fatalf("no %s", l.name)
		}
		attrs[l.name] = "-"
		if v, ok := c.Attr("count"); ok {
			attrs[l.name] = v
		}
		e, ok := sml.Entries(c, l.member)
		if !ok {
			t.Fatalf("%s entries not indexed", l.name)
		}
		entries[l.name] = len(e)
	}
	return attrs, entries
}

// TestStylesCountPreExisting (contract §10: a defect the input had
// never blocks an edit): a styles list whose count attribute the input
// already had wrong (too low, too high) or missing never makes a write
// fail. A write that appends to the list sets its count to its number
// of entries (it rewrites the attribute anyway; writing the true count
// is the one value that does not leave a mismatch); a list the write
// does not append to keeps its attribute as it was. Every count-bearing list, each wrong count, and a write that
// needs no style (a number) and one appending to each of numFmts,
// fonts, fills, borders (each with cellXfs).
func TestStylesCountPreExisting(t *testing.T) {
	xlsxtest.Skip(t, func() {
		writes := []struct {
			name    string
			spec    ops.Spec
			appends []string
		}{
			{"number", &ops.CellSet{At: ops.AtCell("Sheet1!Z9"), Value: ops.Num(5)}, nil},
			{"number format", &ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), NumberFormat: ops.Ptr("0.000")}, []string{"numFmts", "cellXfs"}},
			{"bold", &ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), Bold: ops.Ptr(true)}, []string{"fonts", "cellXfs"}},
			{"fill", &ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), Fill: ops.Ptr("FF0000")}, []string{"fills", "cellXfs"}},
			{"border", &ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), Border: ops.Ptr("thin")}, []string{"borders", "cellXfs"}},
		}
		for _, l := range countedLists {
			for _, off := range []string{"1", "3", "-"} {
				in, err := brokenStylesBook(countedStyles(l.name, off)).Write(t.TempDir(), "in.xlsx")
				if err != nil {
					t.Fatal(err)
				}
				data, err := os.ReadFile(in) //nolint:gosec // test input
				if err != nil {
					t.Fatal(err)
				}
				inAttrs, _ := listCounts(t, data)
				for _, w := range writes {
					out := filepath.Join(t.TempDir(), "out.xlsx")
					if _, err := Run(in, ops.NewPlan(w.spec), Options{Out: out}); err != nil {
						t.Errorf("%s count %s, %s: %v", l.name, off, w.name, err)
						continue
					}
					written, err := os.ReadFile(out) //nolint:gosec // test output
					if err != nil {
						t.Fatal(err)
					}
					attrs, entries := listCounts(t, written)
					for _, m := range countedLists {
						switch {
						case slices.Contains(w.appends, m.name):
							if attrs[m.name] != strconv.Itoa(entries[m.name]) || entries[m.name] != 3 {
								t.Errorf("%s count %s, %s: %s count %s, %d entries; want 3 and 3", l.name, off, w.name, m.name, attrs[m.name], entries[m.name])
							}
						case attrs[m.name] != inAttrs[m.name]:
							t.Errorf("%s count %s, %s: untouched %s count %s, was %s", l.name, off, w.name, m.name, attrs[m.name], inAttrs[m.name])
						}
					}
				}
			}
		}
	})
}

// TestStylesAlternateContentAmbiguous: an mc:AlternateContent whose
// branches hold different numbers of xfs leaves every index after it
// underived, so a write that needs a style refuses with
// unreadable_target naming the styles part, read shows dates as numbers
// with a note, and a write that needs no style still runs (contract
// §10).
func TestStylesAlternateContentAmbiguous(t *testing.T) {
	xlsxtest.Skip(t, func() {
		styles := strings.Replace(altStyles(), `</mc:Choice>`, `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></mc:Choice>`, 1)
		book := brokenStylesBook(styles)
		book.Sheets[0].Rows = `<row r="3"><c r="A3" s="1"><v>45352</v></c><c r="B3" s="2"><v>45352</v></c></row>`
		in, err := book.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		_, err = Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Sheet1!C3"), Value: ops.DateOf("2024-03-02")}), Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || !strings.Contains(e.Detail, "cellXfs holds an mc:AlternateContent") {
			t.Errorf("a date write: %v, want unreadable_target on cellXfs", err)
		}
		if _, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Sheet1!C3"), Value: ops.Num(5)}), Options{DryRun: true}); err != nil {
			t.Errorf("a number write: %v", err)
		}
		data, err := os.ReadFile(in) //nolint:gosec // test input
		if err != nil {
			t.Fatal(err)
		}
		res, err := read.Cells(data, read.CellsRequest{Range: "Sheet1!A3:B3"}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		got, err := cli.Marshal(res)
		if err != nil {
			t.Fatal(err)
		}
		if !strings.Contains(string(got), `"B3":45352`) || !strings.Contains(string(got), "the styles part cannot be read") {
			t.Errorf("read: %s, want B3 a number and a note", got)
		}
	})
}
