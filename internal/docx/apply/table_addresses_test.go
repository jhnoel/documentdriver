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
