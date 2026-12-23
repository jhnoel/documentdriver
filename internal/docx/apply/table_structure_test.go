package apply

import (
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// tableXML returns the document's first table's markup.
func tableXML(t *testing.T, path string) string {
	t.Helper()
	x := mainXML(t, path)
	i, j := strings.Index(x, "<w:tbl>"), strings.LastIndex(x, "</w:tbl>")
	if i < 0 || j < 0 {
		return ""
	}
	return x[i : j+len("</w:tbl>")]
}

// TestTableStructureOps: each structural operation's output in the modes
// it runs in.
func TestTableStructureOps(t *testing.T) {
	for _, c := range []struct {
		name, mode, op string
		want, not      []string
	}{
		{"row insert after, tracked", "track", `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":2,"as":"r"},{"op":"cell.format","at":"$r/row:2/cell:2","format":{"fill":"#00FF00"}}]`,
			[]string{`</w:tr><w:tr><w:trPr><w:cantSplit/><w:ins w:id="1" w:author="Ann"`, `<w:shd w:val="clear" w:fill="00FF00"/>`, `<w:t>A2</w:t>`},
			nil},
		{"row insert before, direct", "direct", `[{"op":"row.insert","at":"table:1/row:1","position":"before","count":1}]`,
			[]string{`<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p w14:paraId=`},
			[]string{"w:ins"}},
		{"row delete, tracked", "track", `[{"op":"row.delete","at":"table:1/row:2","count":1}]`,
			[]string{`<w:trPr><w:del w:id=`, `<w:delText>A2</w:delText>`},
			nil},
		{"row delete, direct", "direct", `[{"op":"row.delete","at":"table:1/row:1","count":1}]`,
			[]string{`<w:t>A2</w:t>`},
			[]string{"A1", "w:del"}},
		{"own inserted row deleted, tracked", "track", `[{"op":"row.insert","at":"table:1/row:2","position":"after","count":1},{"op":"row.delete","at":"table:1/row:3","count":1}]`,
			[]string{`<w:t>B2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>`},
			[]string{"w:ins", "w:del"}},
		{"column insert", "direct", `[{"op":"column.insert","at":"table:1/column:1","position":"after","count":1}]`,
			[]string{`<w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="3000"/>`, `A1</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p w14:paraId=`},
			nil},
		{"column insert with cells", "direct", `[{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"cells":["<b>new</b>"],"as":"c"},{"op":"text.insert","at":"$c_r2c1","position":"after","with":"filled"}]`,
			[]string{`<w:rPr><w:b/></w:rPr><w:t>new</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000012"><w:r><w:t>B1`, `<w:r><w:t>filled</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000022"><w:r><w:t>B2`},
			nil},
		{"column delete", "direct", `[{"op":"column.delete","at":"table:1/column:1","count":1}]`,
			[]string{`<w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>`, "B1", "B2"},
			[]string{"A1", "A2"}},
		{"row insert without count, tracked", "track", `[{"op":"row.insert","at":"table:1/row:1","position":"after","cells":["one"]}]`,
			[]string{`</w:tr><w:tr><w:trPr><w:cantSplit/><w:ins `, `<w:t>one</w:t></w:r></w:ins>`},
			nil},
		{"row insert without count, direct", "direct", `[{"op":"row.insert","at":"table:1/row:1","position":"before"}]`,
			[]string{`</w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p w14:paraId=`},
			[]string{"w:ins"}},
		{"row delete without count, tracked", "track", `[{"op":"row.delete","at":"table:1/row:2"}]`,
			[]string{`<w:trPr><w:del w:id=`, `<w:t>A1</w:t>`, `<w:delText>A2</w:delText>`},
			nil},
		{"column insert without count", "direct", `[{"op":"column.insert","at":"table:1/column:1","position":"after","cells":["one"]}]`,
			[]string{`<w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="3000"/>`, `<w:t>one</w:t>`},
			nil},
		{"column delete without count", "direct", `[{"op":"column.delete","at":"table:1/column:1"}]`,
			[]string{`<w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>`, "B1", "B2"},
			[]string{"A1", "A2"}},
		{"merge across", "direct", `[{"op":"cell.merge","at":"table:1/row:1/cell:1","row_span":1,"column_span":2}]`,
			[]string{`<w:tcPr><w:tcW w:w="0" w:type="auto"/><w:gridSpan w:val="2"/></w:tcPr><w:p w14:paraId="00000011"><w:r><w:t>A1</w:t></w:r></w:p><w:p w14:paraId="00000012"><w:r><w:t>B1</w:t></w:r></w:p></w:tc></w:tr>`},
			nil},
		{"merge down", "direct", `[{"op":"cell.merge","at":"table:1/row:1/cell:2","row_span":2,"column_span":1}]`,
			[]string{`<w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p w14:paraId="00000012"><w:r><w:t>B1</w:t></w:r></w:p><w:p w14:paraId="00000022"><w:r><w:t>B2</w:t></w:r></w:p></w:tc>`, `<w:tc><w:tcPr><w:vMerge w:val="continue"/></w:tcPr><w:p w14:paraId=`},
			nil},
		{"merge then split", "direct", `[{"op":"cell.merge","at":"table:1/row:1/cell:1","row_span":2,"column_span":2},{"op":"cell.split","at":"table:1/row:1/cell:1"}]`,
			[]string{`A1`, `B2`},
			[]string{"gridSpan", "vMerge"}},
		{"table delete, tracked", "track", `[{"op":"table.delete","at":"table:1"}]`,
			[]string{`<w:delText>A1</w:delText>`, `<w:trPr><w:cantSplit/><w:del w:id=`},
			nil},
		{"table delete, direct", "direct", `[{"op":"table.delete","at":"table:1"}]`,
			[]string{`<w:p w14:paraId="0000000A"/><w:p w14:paraId="0000000B"/>`},
			[]string{"w:tbl"}},
	} {
		path := writeDocx(t, gridBody)
		r := commit(t, path, opsText(t, path, c.mode, c.op))
		if r.Outcome != Committed {
			t.Errorf("%s: %+v", c.name, r.Diagnostic)
			continue
		}
		got := mainXML(t, path)
		for _, w := range c.want {
			if !strings.Contains(got, w) {
				t.Errorf("%s: no %s in\n%s", c.name, w, tableXML(t, path))
			}
		}
		for _, w := range c.not {
			if strings.Contains(tableXML(t, path), w) {
				t.Errorf("%s: %s left in\n%s", c.name, w, tableXML(t, path))
			}
		}
	}
}

// TestTableStructureRefusals: the guards refuse at the operation, before
// anything changes, the same in both modes except the track refusal of
// the edits Word does not track.
func TestTableStructureRefusals(t *testing.T) {
	merged := strings.Replace(gridBody, `<w:tc><w:p w14:paraId="00000021">`, `<w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p w14:paraId="00000021">`, 1)
	merged = strings.Replace(merged, `<w:tc><w:p w14:paraId="00000022"><w:r><w:t>B2</w:t></w:r></w:p></w:tc>`, "", 1)
	foreign := strings.Replace(gridBody, `<w:r><w:t>B2</w:t></w:r>`, `<w:ins w:id="9" w:author="Bob" w:date="2020-01-01T00:00:00Z"><w:r><w:t>B2</w:t></w:r></w:ins>`, 1)
	loose := strings.Replace(gridBody, `<w:gridCol w:w="3000"/>`, `<w:gridCol w:w="3000"/><w:gridCol w:w="960"/>`, 1)
	wide := strings.Replace(merged, `<w:gridSpan w:val="2"/>`, `<w:gridSpan w:val="1001"/>`, 1)
	tall := `<w:tbl><w:tblPr/><w:tblGrid/><w:tr><w:tc><w:tcPr><w:gridSpan w:val="1000"/><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr>` +
		strings.Repeat(`<w:tr><w:tc><w:tcPr><w:gridSpan w:val="1000"/><w:vMerge/></w:tcPr><w:p/></w:tc></w:tr>`, 100) + `</w:tbl><w:p/>`
	for _, c := range []struct {
		name, body, op string
		modes          []string
		code, path     string
	}{
		{"column tracked", gridBody, `[{"op":"column.insert","at":"table:1/column:1","position":"after","count":1}]`, []string{"track"}, "refused_in_mode", "ops[0]"},
		{"merge tracked", gridBody, `[{"op":"cell.merge","at":"table:1/row:1/cell:1","row_span":1,"column_span":2}]`, []string{"track"}, "refused_in_mode", "ops[0]"},
		{"split tracked", merged, `[{"op":"cell.split","at":"table:1/row:2/cell:1"}]`, []string{"track"}, "refused_in_mode", "ops[0]"},
		{"row insert in a merged table", merged, `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1}]`, []string{"track", "direct"}, "operation_failed", "ops[0].at"},
		{"more cells than the row has", gridBody, `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"cells":["a","b","c"]}]`, []string{"track", "direct"}, "operation_failed", "ops[0].cells"},
		{"more cells than the column has", gridBody, `[{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"cells":["a","b","c"]}]`, []string{"direct"}, "operation_failed", "ops[0].cells"},
		{"a column cell's html", gridBody, `[{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"cells":["a","<foo>b</foo>"]}]`, []string{"direct"}, "invalid_operation", "ops[0].cells[1]"},
		{"a column cell alias taken", gridBody, `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<p>x</p>","as":"c_r2c1"},{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"as":"c"}]`, []string{"direct"}, "invalid_operation", "ops[1].as"},
		{"a cell's html", gridBody, `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"cells":["a","<foo>b</foo>"]}]`, []string{"track", "direct"}, "invalid_operation", "ops[0].cells[1]"},
		{"a note in a cell", gridBody, `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"cells":["a<footnote>n</footnote>"]}]`, []string{"track", "direct"}, "invalid_operation", "ops[0].cells[0]<footnote>"},
		{"a cell alias taken", gridBody, `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<p>x</p>","as":"r_r1c2"},{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"as":"r"}]`, []string{"track", "direct"}, "invalid_operation", "ops[1].as"},
		{"row insert in a table narrower than its grid", loose, `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1}]`, []string{"track", "direct"}, "operation_failed", "ops[0].at"},
		{"foreign revision", foreign, `[{"op":"row.delete","at":"table:1/row:1","count":1}]`, []string{"track", "direct"}, "operation_failed", "ops[0].at"},
		{"every row", gridBody, `[{"op":"row.delete","at":"table:1/row:1","count":2}]`, []string{"track", "direct"}, "operation_failed", "ops[0].count"},
		{"every column", gridBody, `[{"op":"column.delete","at":"table:1/column:1","count":2}]`, []string{"direct"}, "operation_failed", "ops[0].count"},
		{"no column", gridBody, `[{"op":"column.delete","at":"table:1/column:3","count":1}]`, []string{"direct"}, "not_found", "ops[0].at"},
		{"merge past the table", gridBody, `[{"op":"cell.merge","at":"table:1/row:2/cell:1","row_span":2,"column_span":1}]`, []string{"direct"}, "operation_failed", "ops[0].row_span"},
		{"split an unmerged cell", gridBody, `[{"op":"cell.split","at":"table:1/row:1/cell:1"}]`, []string{"direct"}, "operation_failed", "ops[0].at"},
		{"split over too many columns", wide, `[{"op":"cell.split","at":"table:1/row:2/cell:1"}]`, []string{"direct"}, "operation_failed", "ops[0].at"},
		{"split into too many cells", tall, `[{"op":"cell.split","at":"table:1/row:1/cell:1"}]`, []string{"direct"}, "operation_failed", "ops[0].at"},
		{"no row", gridBody, `[{"op":"row.insert","at":"table:1/row:3","position":"after","count":1}]`, []string{"track", "direct"}, "not_found", "ops[0].at"},
		{"unbound alias", gridBody, `[{"op":"row.delete","at":"$x/row:1","count":1}]`, []string{"direct"}, "not_found", "ops[0].at"},
	} {
		for _, mode := range c.modes {
			path := writeDocx(t, c.body)
			r, err := runText(path, opsText(t, path, mode, c.op), Options{})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Rejected || r.Diagnostic.Code != c.code || r.Diagnostic.Path != c.path {
				t.Errorf("%s %s: %s %+v, want %s at %s", c.name, mode, r.Outcome, r.Diagnostic, c.code, c.path)
			}
		}
	}
}

// TestDeleteTableInTextBox: a table that is a text box's only block is
// one the markup shows without an address, and table.delete refuses it by
// name in both modes, writing nothing; and a table without rows is refused as unreadable in both
// modes.
func TestDeleteTableInTextBox(t *testing.T) {
	box := `<w:p w14:paraId="0000000A"><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent>` +
		`<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="00000011"><w:r><w:t>in a box</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
		`</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>`
	op := `[{"op":"table.delete","at":"table:1"}]`
	for _, mode := range []string{"track", "direct"} {
		path := writeDocx(t, box)
		r, err := runText(path, opsText(t, path, mode, op), Options{})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected || r.Diagnostic.Code != "operation_failed" || r.Diagnostic.Path != "ops[0].at" || !strings.Contains(r.Diagnostic.Message, "text box") {
			t.Errorf("%s: %s %+v, want operation_failed at ops[0].at naming the text box", mode, r.Outcome, r.Diagnostic)
		}
	}
	rowless := `<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid></w:tbl><w:p w14:paraId="0000000A"/>`
	for _, mode := range []string{"track", "direct"} {
		path := writeDocx(t, rowless)
		r, err := runText(path, opsText(t, path, mode, op), Options{})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected || r.Diagnostic.Code != "unreadable_target" || r.Diagnostic.Path != "ops[0].at" {
			t.Errorf("rowless %s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
	}
}

// TestDeleteRowWithInsertedTextBox: a tracked deletion of a row, or of
// its table, takes the author's own inserted text box away with its
// paragraphs and marks the rest deleted.
func TestDeleteRowWithInsertedTextBox(t *testing.T) {
	box := `<w:ins w:id="5" w:author="Ann" w:date="2020-01-01T00:00:00Z"><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent>` +
		`<w:p w14:paraId="0000BBBB"><w:r><w:t>in a box</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:ins>`
	body := strings.Replace(gridBody, `<w:r><w:t>A1</w:t></w:r>`, box+`<w:r><w:t>A1</w:t></w:r>`, 1)
	for _, op := range []string{`{"op":"table.delete","at":"table:1"}`, `{"op":"row.delete","at":"table:1/row:1","count":1}`} {
		path := writeDocx(t, body)
		if _, refused, msg := contractRun(t, path, "track", op); refused != "" {
			t.Errorf("%s: %s: %s", op, refused, msg)
			continue
		}
		got := mainXML(t, path)
		if strings.Contains(got, "in a box") || !strings.Contains(got, `<w:delText>A1</w:delText>`) {
			t.Errorf("%s: the text box is left or the text is not deleted:\n%s", op, got)
		}
	}
}

// TestCopiedContainerNamespaces: a row or cell made like its neighbour
// declares the prefixes the neighbour's w:trPr and w:tcPr declare
// themselves.
func TestCopiedContainerNamespaces(t *testing.T) {
	tcPr := `<w:tcPr xmlns:q="urn:q&amp;r"><w:tcW w:w="2000" w:type="dxa"/><q:z/></w:tcPr>`
	body := strings.Replace(gridBody, `<w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr>`, tcPr, 1)
	body = strings.Replace(body, `<w:trPr><w:cantSplit/></w:trPr>`, `<w:trPr xmlns:q="urn:q"><w:cantSplit/><q:y/></w:trPr>`, 1)
	for op, rows := range map[string]int{
		`{"op":"row.insert","at":"table:1/row:1","position":"after","count":1}`:       2,
		`{"op":"column.insert","at":"table:1/column:1","position":"after","count":1}`: 1,
	} {
		path := writeDocx(t, body)
		if _, refused, msg := contractRun(t, path, "direct", op); refused != "" {
			t.Errorf("%s: %s: %s", op, refused, msg)
			continue
		}
		got := mainXML(t, path)
		if strings.Count(got, `<w:tcPr xmlns:q="urn:q&amp;r">`) != 2 || strings.Count(got, `<w:trPr xmlns:q="urn:q">`) != rows {
			t.Errorf("%s: a copy does not declare its namespaces:\n%s", op, got)
		}
	}
}

// TestInsertTableBeforeMarkers: a table inserted after the last paragraph
// of a cell is followed by a new one, also with a bookmark's end behind
// the paragraph; tracked it is refused in both cases.
func TestInsertTableBeforeMarkers(t *testing.T) {
	op := `{"op":"table.insert","at":"00000022","position":"after","rows":1,"columns":1}`
	for _, end := range []string{"", `<w:bookmarkEnd w:id="1"/>`} {
		body := strings.Replace(gridBody, `<w:p w14:paraId="00000022">`, `<w:bookmarkStart w:id="1" w:name="x"/><w:p w14:paraId="00000022">`, 1)
		body = strings.Replace(body, `<w:t>B2</w:t></w:r></w:p>`, `<w:t>B2</w:t></w:r></w:p>`+end, 1)
		if end == "" {
			body = strings.Replace(body, `<w:bookmarkStart w:id="1" w:name="x"/>`, "", 1)
		}
		path := writeDocx(t, body)
		if _, refused, _ := contractRun(t, path, "track", op); refused != "refused_in_mode ops[0]" {
			t.Errorf("tracked before %q: refused %q", end, refused)
		}
		if _, refused, msg := contractRun(t, path, "direct", op); refused != "" {
			t.Errorf("direct before %q: %s: %s", end, refused, msg)
			continue
		}
		got := tableXML(t, path)
		i := strings.LastIndex(got, "</w:tbl>"+end+"<w:p")
		if i < 0 || !strings.HasSuffix(got, "</w:p></w:tc></w:tr></w:tbl>") && !strings.HasSuffix(got, "/></w:tc></w:tr></w:tbl>") {
			t.Errorf("before %q the cell does not end in a paragraph:\n%s", end, got)
		}
	}
}

// TestInsertRowCells: row.insert fills its new row from cells, the cells
// left out empty, and a later operation of the plan writes to a cell's
// paragraph by its alias, whose address the result gives. read shows the
// row as written; tracked, rejecting it gives the input back.
func TestInsertRowCells(t *testing.T) {
	path := writeDocx(t, gridBody)
	input := mainXML(t, path)
	for _, mode := range []string{"direct", "track"} {
		out := filepath.Join(t.TempDir(), "out.docx")
		ops := `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"cells":["<b>new</b> &amp; \"text\""],"as":"r"},` +
			`{"op":"text.insert","at":"$r_r1c2","position":"after","with":"filled"}]`
		if err := runPlan(path, out, mode, ops); err != nil {
			t.Fatalf("%s: %v", mode, err)
		}
		if mode == "track" {
			back := filepath.Join(t.TempDir(), "back.docx")
			if err := settleFile(out, back, false); err != nil {
				t.Fatal(err)
			}
			if got := mainXML(t, back); got != input {
				t.Errorf("rejected:\n%s\nwant\n%s", got, input)
			}
			if got := tableXML(t, out); !strings.Contains(got, `<w:trPr><w:cantSplit/><w:ins `) || strings.Count(got, "<w:ins ") < 3 {
				t.Errorf("the row and its text are not recorded as inserted:\n%s", got)
			}
			out = settled(t, out)
		}
		row := regexp.MustCompile(` w14:paraId="[0-9A-F]{8}"| xml:space="preserve"`).ReplaceAllString(strings.Split(tableXML(t, out), "<w:tr>")[2], "")
		if want := `<w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>new</w:t></w:r><w:r><w:t> &amp; "text"</w:t></w:r></w:p></w:tc>` +
			`<w:tc><w:p><w:r><w:t>filled</w:t></w:r></w:p></w:tc></w:tr>`; row != want {
			t.Errorf("%s: the new row is\n%s\nwant\n%s", mode, row, want)
		}
		r, err := runText(path, opsText(t, path, mode, ops), Options{View: viewOpt})
		if err != nil || r.Outcome != Previewed {
			t.Fatalf("%s: %+v, %v", mode, r, err)
		}
		id := r.Aliases["r_r1c2"]
		if r.Aliases["r/row:1"] != "table:1/row:2" || !strings.Contains(string(zipEntries(t, r.Snapshot)["word/document.xml"]), `w14:paraId="`+id+`"`) {
			t.Errorf("%s: aliases %v", mode, r.Aliases)
		}
		if doc, err := project(out); err != nil || !strings.Contains(doc, "<b>new</b> &amp; ") || !strings.Contains(doc, "filled") {
			t.Errorf("%s: read does not show the row: %v", mode, err)
		}
	}
}
