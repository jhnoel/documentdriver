package apply

import (
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Net-nothing plans (rulings R2): a table or defined name deleted and
// made again as read showed it, and a sheet renamed and renamed back,
// write nothing: no part, no fullCalcOnLoad, no stale-values hazard.
// The edit layer puts the input's own bytes back (R2(b)); the
// recalculation flag follows what the plan leaves, not what it touched.

// readdBook is the workbook of the net-nothing rows:
//
//   - Data: header cells a, b (A1:B1) and c, d (D1:E1) over two data
//     rows; the tables TA on A1:B3 and TB on D1:E3, in that order in
//     its tableParts, its relationships and the content types.
//   - More: the table TC on A1:A2 (header x) and TD on C1:C2 (header y,
//     the one table in TableStyleLight9; the others are in
//     TableStyleMedium2), after Data's tables in
//     every list.
//   - Bet History: values in A1:B2; Other reads it in formulas written
//     with the quotes the name needs.
//
// The defined names: First (Data!$A$1), Mid (scope Data, stored with
// &apos; as Excel writes in some files), Filter (scope Bet History,
// hidden, &apos;-quoted) and Last (0.5), in that order. calcPr has no
// fullCalcOnLoad.
func readdBook() xlsxtest.Book {
	tbl := func(id, name, ref, style, cols string) string {
		return `<table id="` + id + `" name="` + name + `" displayName="` + name + `" ref="` + ref + `" totalsRowShown="0"><autoFilter ref="` + ref + `"/>` + cols +
			`<tableStyleInfo name="` + style + `" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`
	}
	is := func(ref, s string) string { return `<c r="` + ref + `" t="inlineStr"><is><t>` + s + `</t></is></c>` }
	return xlsxtest.Book{
		DefinedNames: `<definedName name="First">Data!$A$1</definedName>` +
			`<definedName name="Mid" localSheetId="0">&apos;Data&apos;!$B$2</definedName>` +
			`<definedName name="Filter" localSheetId="2" hidden="1">&apos;Bet History&apos;!$A$1:$B$2</definedName>` +
			`<definedName name="Last">0.5</definedName>`,
		CalcPr: `<calcPr calcId="191029"/>`,
		Sheets: []xlsxtest.Sheet{
			{Name: "Data", Dimension: "A1:E3",
				Rows: `<row r="1">` + is("A1", "a") + is("B1", "b") + is("D1", "c") + is("E1", "d") + `</row>` +
					`<row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c><c r="D2"><v>3</v></c><c r="E2"><v>4</v></c></row>` +
					`<row r="3"><c r="A3"><v>5</v></c><c r="B3"><v>6</v></c><c r="D3"><v>7</v></c><c r="E3"><v>8</v></c></row>`,
				Tables: []string{
					tbl("1", "TA", "A1:B3", "TableStyleMedium2", `<tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns>`),
					tbl("2", "TB", "D1:E3", "TableStyleMedium2", `<tableColumns count="2"><tableColumn id="1" name="c"/><tableColumn id="2" name="d"/></tableColumns>`),
				}},
			{Name: "More", Dimension: "A1:C2", Rows: `<row r="1">` + is("A1", "x") + is("C1", "y") + `</row><row r="2"><c r="A2"><v>1</v></c><c r="C2"><v>2</v></c></row>`,
				Tables: []string{tbl("3", "TC", "A1:A2", "TableStyleMedium2", `<tableColumns count="1"><tableColumn id="1" name="x"/></tableColumns>`),
					tbl("4", "TD", "C1:C2", "TableStyleLight9", `<tableColumns count="1"><tableColumn id="1" name="y"/></tableColumns>`)}},
			{Name: "Bet History", Dimension: "A1:B2", Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c></row><row r="2"><c r="A2"><v>3</v></c><c r="B2"><v>4</v></c></row>`},
			{Name: "Other", Dimension: "A1:B1", Rows: `<row r="1"><c r="A1"><f>'Bet History'!A1*2</f><v>2</v></c><c r="B1"><f>SUM('Bet History'!A1:B2)</f><v>10</v></c></row>`},
		},
	}
}

// readdRun applies specs to readdBook and returns the result, the
// input's bytes and the output's (nil when nothing was written).
func readdRun(t *testing.T, specs ...ops.Spec) (*Result, []byte, []byte) {
	t.Helper()
	res, before, after, err := tbRun(t, readdBook(), specs...)
	if err != nil {
		t.Fatal(err)
	}
	return res, before, after
}

// staleOf reports whether res carries the stale-values hazard.
func staleOf(res *Result) bool {
	for _, h := range res.Hazards {
		if h.Kind == "stale-values" {
			return true
		}
	}
	return false
}

// TestReaddWritesNothing: each plan leaves what read shows as it was,
// so it writes no part, reports no stale-values and lists nothing
// changed or deleted.
func TestReaddWritesNothing(t *testing.T) {
	xlsxtest.Skip(t, func() {
		dataScope := &ops.NameScope{Raw: "sheet:Data", Sheet: "Data"}
		addTA := &ops.TableAdd{At: ops.AtRange("Data!A1:B3"), Name: "TA", Style: ops.Ptr("TableStyleMedium2")}
		addTB := &ops.TableAdd{At: ops.AtRange("Data!D1:E3"), Name: "TB", Style: ops.Ptr("TableStyleMedium2")}
		for _, tc := range []struct {
			name  string
			specs []ops.Spec
		}{
			{"table first on its sheet", []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TA")}, addTA}},
			{"table last on its sheet", []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TB")}, addTB}},
			{"two tables, made again in the other order", []ops.Spec{
				&ops.TableDelete{At: ops.AtTable("table:TA")}, &ops.TableDelete{At: ops.AtTable("table:TB")}, addTB, addTA}},
			{"table on the last sheet", []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TC")},
				&ops.TableAdd{At: ops.AtRange("More!A1:A2"), Name: "TC", Style: ops.Ptr("TableStyleMedium2")}}},
			{"workbook name", []ops.Spec{&ops.NameDelete{At: ops.AtName("name:First")},
				&ops.NameAdd{Name: "First", RefersTo: "=Data!$A$1"}}},
			{"sheet name stored with &apos;", []ops.Spec{&ops.NameDelete{At: ops.AtName("name:Data!Mid")},
				&ops.NameAdd{Name: "Mid", RefersTo: "='Data'!$B$2", Scope: dataScope}}},
			{"sheet renamed and back, names with &apos;", []ops.Spec{
				&ops.SheetRename{At: ops.AtSheet("sheet:Bet History"), Name: "X"}, &ops.SheetRename{At: ops.AtSheet("sheet:X"), Name: "Bet History"}}},
			{"sheet renamed and back through a name that needs quotes", []ops.Spec{
				&ops.SheetRename{At: ops.AtSheet("sheet:Bet History"), Name: "Y Z"}, &ops.SheetRename{At: ops.AtSheet("sheet:Y Z"), Name: "Bet History"}}},
			{"sheet named in quotes by choice, renamed and back", []ops.Spec{
				&ops.SheetRename{At: ops.AtSheet("sheet:Data"), Name: "Tmp"}, &ops.SheetRename{At: ops.AtSheet("sheet:Tmp"), Name: "Data"}}},
			{"name set and set back", []ops.Spec{&ops.NameSet{At: ops.AtName("name:Data!Mid"), RefersTo: "=Data!$B$3"},
				&ops.NameSet{At: ops.AtName("name:Data!Mid"), RefersTo: "='Data'!$B$2"}}},
		} {
			res, _, after := readdRun(t, tc.specs...)
			if after != nil || len(res.Parts) != 0 {
				t.Errorf("%s: wrote %v", tc.name, res.Parts)
			}
			if staleOf(res) {
				t.Errorf("%s: stale-values reported", tc.name)
			}
			if len(res.Changed) != 0 || len(res.Deleted) != 0 {
				t.Errorf("%s: changed %v, deleted %v", tc.name, res.ChangedIDs, res.Deleted)
			}
		}
	})
}

// TestReaddEveryNameKeepsBytes: deleting every name and making three of
// them again writes the workbook without Filter, and the three as the
// input stored them, in the input's order (&apos; kept).
func TestReaddEveryNameKeepsBytes(t *testing.T) {
	xlsxtest.Skip(t, func() {
		res, _, after := readdRun(t, &ops.NameDelete{At: ops.AtName("name:First")}, &ops.NameDelete{At: ops.AtName("name:Data!Mid")},
			&ops.NameDelete{At: ops.AtName("name:'Bet History'!Filter")}, &ops.NameDelete{At: ops.AtName("name:Last")},
			&ops.NameAdd{Name: "Last", RefersTo: "=0.5"}, &ops.NameAdd{Name: "First", RefersTo: "=Data!$A$1"},
			&ops.NameAdd{Name: "Mid", RefersTo: "='Data'!$B$2", Scope: &ops.NameScope{Raw: "sheet:Data", Sheet: "Data"}})
		if after == nil {
			t.Fatalf("nothing written: %v", res.Parts)
		}
		wb := partOf(t, after, "xl/workbook.xml")
		want := `<definedNames><definedName name="First">Data!$A$1</definedName>` +
			`<definedName name="Mid" localSheetId="0">&apos;Data&apos;!$B$2</definedName>` +
			`<definedName name="Last">0.5</definedName></definedNames>`
		if !strings.Contains(wb, want) {
			t.Errorf("definedNames:\n got %s\nwant %s", between(wb, "<definedNames", "</definedNames>"), want)
		}
	})
}

// TestReaddPartialKeepsUnitBytes: a sheet renamed and back in a plan
// that also sets a value writes the value, asks for recalculation, and
// keeps every defined name's bytes (&apos; included) and the sheet
// entry as the input stored them (R2(b) per unit).
func TestReaddPartialKeepsUnitBytes(t *testing.T) {
	xlsxtest.Skip(t, func() {
		res, before, after := readdRun(t,
			&ops.SheetRename{At: ops.AtSheet("sheet:Bet History"), Name: "X"}, &ops.SheetRename{At: ops.AtSheet("sheet:X"), Name: "Bet History"},
			&ops.CellSet{At: ops.AtCell("Data!A2"), Value: ops.Num(9)})
		if after == nil {
			t.Fatalf("nothing written: %v", res.Parts)
		}
		if !staleOf(res) {
			t.Error("a value changed but no stale-values")
		}
		was, now := partOf(t, before, "xl/workbook.xml"), partOf(t, after, "xl/workbook.xml")
		for _, el := range []string{"<definedNames", "<sheets"} {
			if w, n := between(was, el, "</"+el[1:]+">"), between(now, el, "</"+el[1:]+">"); w != n {
				t.Errorf("%s changed:\n was %s\n now %s", el, w, n)
			}
		}
		for _, p := range []string{"/xl/worksheets/sheet4.xml"} {
			for _, got := range res.Parts {
				if got == p {
					t.Errorf("%s written: the rename's formulas are back as they were", p)
				}
			}
		}
	})
}

// TestReaddDifferentStillWrites: a table or name made again with
// anything read shows differently is a change: it is written and read
// shows it.
func TestReaddDifferentStillWrites(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, tc := range []struct {
			name, want string
			specs      []ops.Spec
		}{
			{"table at another range", `"ref":"Data!A1:B2"`, []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TA")},
				&ops.TableAdd{At: ops.AtRange("Data!A1:B2"), Name: "TA", Style: ops.Ptr("TableStyleMedium2")}}},
			{"table under another name", `"name":"TZ"`, []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TA")},
				&ops.TableAdd{At: ops.AtRange("Data!A1:B3"), Name: "TZ", Style: ops.Ptr("TableStyleMedium2")}}},
			{"table in another style", `TableStyleLight9" showFirstColumn="0" showLastColumn="0" showRowStripes="1"`, []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TA")},
				&ops.TableAdd{At: ops.AtRange("Data!A1:B3"), Name: "TA", Style: ops.Ptr("TableStyleLight9")}}},
			{"table without its header row", `"Column1"`, []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TA")},
				&ops.TableAdd{At: ops.AtRange("Data!A1:B3"), Name: "TA", Header: ops.Ptr(false), Style: ops.Ptr("TableStyleMedium2")}}},
			{"name with another formula", `Data!$A$2`, []ops.Spec{&ops.NameDelete{At: ops.AtName("name:First")},
				&ops.NameAdd{Name: "First", RefersTo: "=Data!$A$2"}}},
			{"name in another scope", `<definedName name="First" localSheetId="1">`, []ops.Spec{&ops.NameDelete{At: ops.AtName("name:First")},
				&ops.NameAdd{Name: "First", RefersTo: "=Data!$A$1", Scope: &ops.NameScope{Raw: "sheet:More", Sheet: "More"}}}},
			{"name set to another formula", `<definedName name="Last">0.7</definedName>`, []ops.Spec{&ops.NameSet{At: ops.AtName("name:Last"), RefersTo: "=0.7"}}},
			{"name set away and to a third formula", `<definedName name="Last">0.9</definedName>`, []ops.Spec{&ops.NameSet{At: ops.AtName("name:Last"), RefersTo: "=0.7"},
				&ops.NameSet{At: ops.AtName("name:Last"), RefersTo: "=0.9"}}},
		} {
			res, _, after := readdRun(t, tc.specs...)
			if after == nil {
				t.Errorf("%s: nothing written", tc.name)
				continue
			}
			// A table made again takes the first free part name: TA's.
			all := partOf(t, after, "xl/workbook.xml") + tablesOf(t, after) + partOf(t, after, "xl/tables/table1.xml")
			if !strings.Contains(all, tc.want) {
				t.Errorf("%s: output lacks %s (parts %v)", tc.name, tc.want, res.Parts)
			}
		}
	})
}

// between returns s from the first from through the first to after it
// ("" when either is missing).
func between(s, from, to string) string {
	i := strings.Index(s, from)
	if i < 0 {
		return ""
	}
	j := strings.Index(s[i:], to)
	if j < 0 {
		return ""
	}
	return s[i : i+j+len(to)]
}

// TestRenameBackKeepsEntryBytes: a sheet entry whose name the input
// stores with a character reference (Bet&#32;History) and a defined
// name written with &#39; are written back as the input stored them
// when the sheet is renamed and renamed back: nothing is written.
func TestRenameBackKeepsEntryBytes(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in := readdPatched(t, "xl/workbook.xml", [][2]string{{`<sheet name="Bet History"`, `<sheet name="Bet&#32;History"`}, {`&apos;Bet History&apos;`, `&#39;Bet History&#39;`}})
		res, err := Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Bet History"), Name: "X"},
			&ops.SheetRename{At: ops.AtSheet("sheet:X"), Name: "Bet History"}), Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
		if err != nil {
			t.Fatal(err)
		}
		if res.Saved != "" || len(res.Parts) != 0 || staleOf(res) {
			t.Errorf("wrote %v (stale-values %v)", res.Parts, staleOf(res))
		}
	})
}

// TestReaddIndentedParts: a table deleted and made again writes nothing
// when the sheet's relationships part and the content types hold
// whitespace between their elements (excelize writes them indented).
func TestReaddIndentedParts(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in := readdPatched(t, "xl/worksheets/_rels/sheet1.xml.rels", [][2]string{{`<Relationship Id="rIdT2"`, "\n <Relationship Id=\"rIdT2\""}})
		in = readdRepatch(t, in, "[Content_Types].xml", [][2]string{{`<Override PartName="/xl/tables/table2.xml"`, "\n <Override PartName=\"/xl/tables/table2.xml\""}})
		res, err := Run(in, ops.NewPlan(&ops.TableDelete{At: ops.AtTable("table:TB")},
			&ops.TableAdd{At: ops.AtRange("Data!D1:E3"), Name: "TB", Style: ops.Ptr("TableStyleMedium2")}), Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
		if err != nil {
			t.Fatal(err)
		}
		if res.Saved != "" || len(res.Parts) != 0 {
			t.Errorf("wrote %v", res.Parts)
		}
	})
}

// readdPatched writes readdBook with each pair's first text replaced by
// its second in part (each must be there) and returns its path.
func readdPatched(t *testing.T, part string, repl [][2]string) string {
	t.Helper()
	data, err := readdBook().Bytes()
	if err != nil {
		t.Fatal(err)
	}
	p := filepath.Join(t.TempDir(), "in.xlsx")
	if err := os.WriteFile(p, data, 0o600); err != nil {
		t.Fatal(err)
	}
	return readdRepatch(t, p, part, repl)
}

// readdRepatch rewrites the package at path as readdPatched does.
func readdRepatch(t *testing.T, path, part string, repl [][2]string) string {
	t.Helper()
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	body := string(parts[part])
	for _, r := range repl {
		if !strings.Contains(body, r[0]) {
			t.Fatalf("%s lacks %s", part, r[0])
		}
		body = strings.Replace(body, r[0], r[1], 1)
	}
	parts[part] = []byte(body)
	var members []opc.ZipMember
	for _, name := range slices.Sorted(maps.Keys(parts)) {
		members = append(members, opc.ZipMember{Name: name, Body: string(parts[name])})
	}
	pkg, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, pkg, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestReaddRecalcFromFinalState: the recalculation flag follows what the
// plan leaves. A name set and set back, or a sheet renamed and back, in
// a plan that also changes the document properties writes those only:
// no fullCalcOnLoad, no stale-values.
func TestReaddRecalcFromFinalState(t *testing.T) {
	xlsxtest.Skip(t, func() {
		props := &ops.DocumentSetProperties{Title: ops.Ptr("Readd")}
		for _, tc := range []struct {
			name  string
			specs []ops.Spec
		}{
			{"name set and back", []ops.Spec{&ops.NameSet{At: ops.AtName("name:Last"), RefersTo: "=0.7"}, &ops.NameSet{At: ops.AtName("name:Last"), RefersTo: "=0.5"}, props}},
			{"sheet renamed and back", []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Bet History"), Name: "X"},
				&ops.SheetRename{At: ops.AtSheet("sheet:X"), Name: "Bet History"}, props}},
		} {
			res, _, after := readdRun(t, tc.specs...)
			if after == nil {
				t.Fatalf("%s: nothing written", tc.name)
			}
			if staleOf(res) || strings.Contains(partOf(t, after, "xl/workbook.xml"), "fullCalcOnLoad") {
				t.Errorf("%s: asks for recalculation; parts %v", tc.name, res.Parts)
			}
			for _, p := range res.Parts {
				if !strings.HasPrefix(p, "/docProps/") && p != "/[Content_Types].xml" && p != "/_rels/.rels" {
					t.Errorf("%s: wrote %s", tc.name, p)
				}
			}
		}
	})
}
