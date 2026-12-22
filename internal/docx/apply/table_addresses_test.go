package apply

import (
	"os"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// addressedTables are bodies whose tables hold rows and cells a table
// operation's address counts and others, inside content controls and
// custom XML, it does not. No row or cell has properties.
var addressedTables = map[string]string{
	"plain":          addressedTable(addressedRow("11", "12") + addressedRow("21", "22")),
	"control row":    addressedTable(`<w:sdt><w:sdtContent>` + addressedRow("11", "12") + `</w:sdtContent></w:sdt>` + addressedRow("21", "22") + addressedRow("31", "32")),
	"custom XML row": addressedTable(addressedRow("11", "12") + `<w:customXml w:element="e">` + addressedRow("21", "22") + `</w:customXml>` + addressedRow("31", "32")),
	"control cell":   addressedTable(`<w:tr><w:sdt><w:sdtContent>` + addressedCell("11", "") + `</w:sdtContent></w:sdt>` + addressedCell("12", "") + `</w:tr>` + addressedRow("21", "22")),
	"nested": addressedTable(`<w:tr>`+addressedCell("11", addressedTable(`<w:sdt><w:sdtContent>`+addressedRow("41", "42")+`</w:sdtContent></w:sdt>`+addressedRow("51", "52")))+
		addressedCell("12", "")+`</w:tr>`+addressedRow("21", "22")) + addressedTable(addressedRow("61", "62")),
}

// addressedCell is a table cell of the content before and a paragraph
// whose id ends in id.
func addressedCell(id, before string) string {
	return `<w:tc>` + before + `<w:p w14:paraId="000000` + id + `"><w:r><w:t>` + id + `</w:t></w:r></w:p></w:tc>`
}

// addressedRow is a table row of two cells.
func addressedRow(a, b string) string {
	return `<w:tr>` + addressedCell(a, "") + addressedCell(b, "") + `</w:tr>`
}

// addressedTable is a table of two columns and the given rows.
func addressedTable(rows string) string {
	return `<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/><w:gridCol w:w="100"/></w:tblGrid>` + rows + `</w:tbl>`
}

// TestShownAddressesEdited: every row and cell address read's markup
// shows is the one row.format and cell.format take: the operation changes
// the row or cell read shows it on, and nothing else.
func TestShownAddressesEdited(t *testing.T) {
	// An address, and the first paragraph in the element that shows it.
	shown := regexp.MustCompile(`(?s)<(tr|td) id="([^"]+)".*?<p id="([^"]+)"`)
	for name, body := range addressedTables {
		body += `<w:p w14:paraId="0000000A"/>`
		path := writeDocx(t, body)
		b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		before := mainXML(t, path)
		r, err := read.Read(b, "document", "", read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		markup, _ := r.Object()["markup"].(string)
		count := 0
		for rest := markup; ; count++ {
			m := shown.FindStringSubmatchIndex(rest)
			if m == nil {
				break
			}
			tag, at, para := rest[m[2]:m[3]], rest[m[4]:m[5]], rest[m[6]:m[7]]
			rest = rest[m[5]:]
			op, props := `{"op":"row.format","at":"`+at+`","format":{"height":20}}`, `<w:trPr><w:trHeight w:val="400"/></w:trPr>`
			if tag == "td" {
				op, props = `{"op":"cell.format","at":"`+at+`","format":{"fill":"#ABCDEF"}}`, `<w:tcPr><w:shd w:val="clear" w:fill="ABCDEF"/></w:tcPr>`
			}
			path := writeDocx(t, body)
			if c := commit(t, path, opsText(t, path, "direct", "["+op+"]")); c.Outcome != Committed {
				t.Fatalf("%s: %s: %+v", name, at, c.Diagnostic)
			}
			got := mainXML(t, path)
			if head, tail, ok := strings.Cut(got, props); !ok || head+tail != before {
				t.Errorf("%s: %s changed something else:\n%s", name, at, got)
			} else if _, id, _ := strings.Cut(tail, `w14:paraId="`); !strings.HasPrefix(id, para) {
				t.Errorf("%s: read shows %s on the %s of paragraph %s, the operation changed that of %.8s", name, at, tag, para, id)
			}
		}
		if count < 5 {
			t.Errorf("%s: read shows %d addresses:\n%s", name, count, markup)
		}
	}
}

// TestFormatDividedMerge: cell.format formats every cell of a vertical
// merge as read shows it, and refuses one with a cell inside a content
// control or custom XML, or one such a cell moves to another column. A
// control elsewhere in the table changes nothing.
func TestFormatDividedMerge(t *testing.T) {
	top := `<w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p w14:paraId="00000011"/></w:tc>`
	on := func(id string) string {
		return `<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="000000` + id + `"/></w:tc>`
	}
	control := func(s string) string { return `<w:sdt><w:sdtContent>` + s + `</w:sdtContent></w:sdt>` }
	other := func(id string) string { return addressedCell(id, "") }
	first, second := `<w:tr>`+top+other("12")+`</w:tr>`, `<w:tr>`+on("21")+other("22")+`</w:tr>`
	for _, c := range []struct {
		name, rows, at string
		formatted      int
	}{
		{"a direct merge", first + second, "cell:1", 2},
		{"a control behind the merge", first + second + control(addressedRow("31", "32")), "cell:1", 2},
		{"a control beside the merge", `<w:tr>` + top + control(other("12")) + `</w:tr>` + second, "cell:1", 2},
		{"a row in a control", first + control(second), "cell:1", 0},
		{"a row in a control within", first + control(second) + `<w:tr>` + on("31") + other("32") + `</w:tr>`, "cell:1", 0},
		{"a row in custom XML", first + `<w:customXml w:element="e">` + second + `</w:customXml>`, "cell:1", 0},
		{"a cell in a control", first + `<w:tr>` + control(on("21")) + other("22") + `</w:tr>`, "cell:1", 0},
		{"a control before the merge", `<w:tr>` + control(other("12")) + top + `</w:tr><w:tr>` + on("21") + on("22") + `</w:tr>`, "cell:1", 0},
	} {
		for _, mode := range []string{"track", "direct"} {
			path := writeDocx(t, addressedTable(c.rows)+`<w:p w14:paraId="0000000A"/>`)
			_, refused, msg := contractRun(t, path, mode, `{"op":"cell.format","at":"table:1/row:1/`+c.at+`","format":{"fill":"#ABCDEF"}}`)
			want := ""
			if c.formatted == 0 {
				want = "operation_failed ops[0].at"
			}
			if refused != want {
				t.Errorf("%s, %s: refused %q (%s), want %q", c.name, mode, refused, msg, want)
			}
			if got := mainXML(t, path); strings.Count(got, `w:fill="ABCDEF"`) != c.formatted {
				t.Errorf("%s, %s: not %d cells formatted:\n%s", c.name, mode, c.formatted, got)
			}
		}
	}
}
