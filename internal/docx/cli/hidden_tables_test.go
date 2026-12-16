package docxcli

import (
	"encoding/json"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

// boxDoc is a body whose first paragraph holds a VML text box (read
// shows it as a placeholder) with a tracked insertion in a paragraph of
// its own and a table, then a table read shows.
const boxDoc = `<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"` +
	` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:v="urn:schemas-microsoft-com:vml"><w:body>` +
	`<w:p w14:paraId="0000000A"><w:r><w:t>Before</w:t></w:r><w:r><w:pict><v:shape style="width:100pt;height:50pt"><v:textbox><w:txbxContent>` +
	`<w:p w14:paraId="0000000B"><w:ins w:id="1" w:author="X" w:date="2020-01-01T00:00:00Z"><w:r><w:t>boxed</w:t></w:r></w:ins></w:p>` +
	`<w:tbl><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="0000000C"><w:r><w:t>in box</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
	`<w:p w14:paraId="0000000D"/></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>` +
	`<w:tbl><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="0000000E"><w:r><w:t>shown</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
	`<w:p w14:paraId="0000000F"/></w:body></w:document>`

// TestHiddenTablesAndParagraphs: read's tables and an edit's changed
// agree with what the markup shows (hunt6 #3). A table inside content
// read shows as a placeholder (a text box) is left out of tables with a
// note and refused by name by the table operations, as its paragraphs
// are not addressable; a changed paragraph read does not show is listed
// as {"id"} alone, and the paragraph holding the text box, whose read (a
// placeholder) is the same, is not listed (rulings B15, R1, R3).
func TestHiddenTablesAndParagraphs(t *testing.T) {
	doc := filepath.Join(t.TempDir(), "box.docx")
	writePackage(t, doc, boxDoc)
	code, out, errs := runCLI(t, "read", doc)
	if code != 0 {
		t.Fatalf("read: %v", errs)
	}
	var r struct {
		Markup string `json:"markup"`
		Tables []struct {
			ID string `json:"id"`
		} `json:"tables"`
		Notes []struct{ At, Reason string } `json:"notes"`
	}
	if err := json.Unmarshal([]byte(out), &r); err != nil {
		t.Fatal(err)
	}
	var ids []string
	for _, tb := range r.Tables {
		ids = append(ids, tb.ID)
	}
	if !slices.Equal(ids, []string{"table:2"}) || !strings.Contains(r.Markup, `id="table:2"`) || strings.Contains(r.Markup, `id="table:1"`) {
		t.Errorf("read: tables %v, want [table:2] as the markup shows: %s", ids, r.Markup)
	}
	if !slices.ContainsFunc(r.Notes, func(n struct{ At, Reason string }) bool {
		return n.At == "table:1" && strings.Contains(n.Reason, "placeholder")
	}) {
		t.Errorf("read: no note for the table read does not show: %+v", r.Notes)
	}

	for _, at := range []string{"table:1", "table:1/row:1", "table:1/row:1/cell:1", "table:1/column:1"} {
		op := `{"op":"table.delete","at":"table:1"}`
		switch {
		case strings.Contains(at, "cell"):
			op = `{"op":"cell.format","at":"` + at + `","format":{"vertical_alignment":"top"}}`
		case strings.Contains(at, "row"):
			op = `{"op":"row.insert","at":"` + at + `","position":"after","count":1}`
		case strings.Contains(at, "column"):
			op = `{"op":"column.insert","at":"` + at + `","position":"after","count":1}`
		}
		code, _, errs := applyPlan(t, doc, `{"change_mode":"direct","ops":[`+op+`]}`, "--dry-run")
		if code != 1 || len(errs) != 1 || errs[0].Code != "operation_failed" || errs[0].Path != "ops[0].at" || !strings.Contains(errs[0].Message, "placeholder") {
			t.Errorf("%s: %d %+v, want operation_failed at ops[0].at naming the placeholder", op, code, errs)
		}
	}

	hidden := map[string]bool{"0000000B": true, "0000000C": true, "0000000D": true}
	usable := func(name string, res map[string]any) {
		t.Helper()
		for _, u := range res["changed"].([]any) {
			e := u.(map[string]any)
			id, _ := e["id"].(string)
			_, ok := e["html"]
			if hidden[id] && (ok || len(e) != 1) {
				t.Errorf("%s: changed entry %v of a paragraph read does not show is not {id} alone", name, e)
			}
			if !ok && !hidden[id] && !strings.HasPrefix(id, "table:") && !strings.HasPrefix(id, "section:") {
				t.Errorf("%s: changed entry %v has no html", name, e)
			}
		}
	}
	code, res, errs := applyPlan(t, doc, `{"change_mode":"direct","ops":[{"op":"row.insert","at":"table:2/row:1","position":"after","count":1}]}`, "--dry-run")
	if code != 0 {
		t.Fatalf("row.insert table:2: %v", errs)
	}
	usable("row.insert", res)

	code, res, errs = applyPlan(t, doc, `{"change_mode":"direct","ops":[{"op":"revision.accept","all":true}]}`, "--dry-run")
	if code != 0 {
		t.Fatalf("revision.accept: %v", errs)
	}
	usable("revision.accept", res)
	var got []string
	for _, u := range res["changed"].([]any) {
		got = append(got, u.(map[string]any)["id"].(string))
	}
	if !slices.Equal(got, []string{"0000000B"}) {
		t.Errorf("revision.accept: changed %v, want the text box's paragraph alone, [0000000B]", got)
	}
	code, res, errs = applyPlan(t, doc, `{"change_mode":"direct","ops":[{"op":"revision.accept","all":true}]}`, "--dry-run", "--changed", "ids")
	if code != 0 {
		t.Fatalf("revision.accept --changed ids: %v", errs)
	}
	if got := res["changed"].([]any); len(got) != 1 || got[0] != "0000000B" {
		t.Errorf("revision.accept --changed ids: %v, want [0000000B]", got)
	}
}
