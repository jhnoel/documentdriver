package apply

import (
	"slices"
	"strings"
	"testing"
)

// mergedBody is a table whose second column is vertically merged over
// two rows: paragraph 00000022 is in the continuation cell, which read
// folds into the rowspan of the cell above and does not show; 00000032
// is in a table nested in that continuation cell. 00000012 is the
// merged cell's own paragraph, which read shows.
const mergedBody = `<w:tbl><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>` +
	`<w:tr><w:tc><w:p w14:paraId="00000011"><w:r><w:t>a1</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p w14:paraId="00000012"><w:r><w:t>b1</w:t></w:r></w:p></w:tc></w:tr>` +
	`<w:tr><w:tc><w:p w14:paraId="00000021"><w:r><w:t>a2</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000022"><w:r><w:t>b2</w:t></w:r></w:p>` +
	`<w:tbl><w:tblGrid><w:gridCol w:w="1000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="00000032"><w:r><w:t>b2 nested</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
	`<w:p w14:paraId="00000023"/></w:tc></w:tr>` +
	`</w:tbl><w:p w14:paraId="0000000A"/>`

// TestHiddenParagraphNotFound: a paragraph read does not show (in a
// vertically merged continuation cell, or nested in one) is not_found at
// at for every operation that takes a paragraph address, in both modes,
// as an address no paragraph holds is (R3); the merged cell's own
// paragraph is accepted.
func TestHiddenParagraphNotFound(t *testing.T) {
	for _, id := range []string{"00000022", "00000032"} {
		for _, op := range []string{
			`{"op":"paragraph.format","at":"` + id + `","alignment":"center"}`,
			`{"op":"text.replace","at":"` + id + `","select":"b2","with":"x"}`,
			`{"op":"text.insert","at":"` + id + `","position":"after","with":"x"}`,
			`{"op":"paragraph.insert","at":"` + id + `","position":"after","html":"<p>x</p>"}`,
			`{"op":"comment.add","at":"` + id + `","text":"c"}`,
			`{"op":"bookmark.add","at":"` + id + `","name":"B"}`,
		} {
			for _, mode := range []string{"track", "direct"} {
				path := writeDocx(t, mergedBody)
				r, err := runText(path, opsText(t, path, mode, "["+op+"]"), Options{})
				if err != nil {
					t.Fatal(err)
				}
				if r.Outcome != Rejected || r.Diagnostic.Code != "not_found" || r.Diagnostic.Path != "ops[0].at" {
					t.Errorf("%s %s: %s %+v, want not_found at ops[0].at", op, mode, r.Outcome, r.Diagnostic)
				}
			}
		}
	}
	path := writeDocx(t, mergedBody)
	r := commit(t, path, opsText(t, path, "direct", `[{"op":"paragraph.format","at":"00000012","alignment":"center"}]`))
	if r.Outcome != Committed {
		t.Fatalf("the merged cell's own paragraph: %s %+v", r.Outcome, r.Diagnostic)
	}
}

// TestHiddenHeaderParagraph: in a header table with a rowspan, the
// continuation cell's paragraph is neither listed by find nor accepted
// by apply (not_found at at); the paragraphs read shows are both.
func TestHiddenHeaderParagraph(t *testing.T) {
	path := chromeDocFrom(t, `<section data-section="1"><header><table><tr><td rowspan="2">top</td><td>b1</td></tr><tr><td>b2</td></tr></table></header><p>Body</p></section>`)
	// Header paragraphs in order: top 1A000001, b1 1A000002, the
	// continuation cell's 1A000003, b2 1A000004, then the one after the
	// table.
	if xml := string(zipEntries(t, mustRead(t, path))["word/header1.xml"]); !strings.Contains(xml, `<w:vMerge/></w:tcPr><w:p w14:paraId="1A000003"/>`) {
		t.Fatalf("fixture: 1A000003 is not the continuation cell's paragraph:\n%s", xml)
	}
	var ids []string
	for _, m := range findIn(t, path, "", "markup") {
		if m.story == "header" {
			ids = append(ids, m.id)
		}
	}
	if slices.Contains(ids, "1A000003") || !slices.Contains(ids, "1A000004") {
		t.Errorf("find lists header paragraphs %v, want 1A000004 and not 1A000003", ids)
	}
	for id, want := range map[string]string{"1A000003": "not_found", "1A000004": ""} {
		r, err := runText(path, opsText(t, path, "direct", `[{"op":"text.replace","at":"`+id+`","select":"b2","with":"x"}]`), Options{})
		if err != nil {
			t.Fatal(err)
		}
		got := ""
		if r.Diagnostic != nil {
			got = r.Diagnostic.Code
		}
		if id == "1A000004" && r.Outcome != Previewed || want != "" && (got != want || r.Diagnostic.Path != "ops[0].at") {
			t.Errorf("text.replace at %s: %s %+v, want %q", id, r.Outcome, r.Diagnostic, want)
		}
	}
}
