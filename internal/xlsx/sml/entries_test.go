package sml

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestEntries holds Entries to its rule: members are entries, an
// mc:AlternateContent is its Fallback's members when every branch holds
// as many, other elements are not entries, and a disagreeing or nested
// AlternateContent stops the indexing.
func TestEntries(t *testing.T) {
	const (
		head = `<cellXfs xmlns="` + NSMain + `" xmlns:mc="` + NSMC + `" xmlns:o="urn:test:other">`
		xf   = `<xf numFmtId="1"/>`
	)
	ac := func(choice, fallback string) string {
		return `<mc:AlternateContent><mc:Choice Requires="o">` + choice + `</mc:Choice>` + fallback + `</mc:AlternateContent>`
	}
	for _, c := range []struct {
		name, body string
		n          int
		ok         bool
		ids        string // numFmtId of each entry
	}{
		{"plain", xf + xf, 2, true, "11"},
		{"other namespace", xf + `<o:xf/>` + xf, 2, true, "11"},
		{"alternate", xf + ac(xf, `<mc:Fallback><xf numFmtId="2"/></mc:Fallback>`) + xf, 3, true, "121"},
		{"alternate of two", ac(xf+xf, `<mc:Fallback><xf numFmtId="2"/><xf numFmtId="3"/></mc:Fallback>`), 2, true, "23"},
		{"empty alternate", xf + ac(`<o:x/>`, `<mc:Fallback/>`) + xf, 2, true, "11"},
		{"branches differ", xf + ac(xf+xf, `<mc:Fallback>`+xf+`</mc:Fallback>`) + xf, 1, false, "1"},
		{"no fallback", xf + ac(xf, "") + xf, 1, false, "1"},
		{"nested", ac(ac(xf, `<mc:Fallback>`+xf+`</mc:Fallback>`), `<mc:Fallback>`+xf+`</mc:Fallback>`), 0, false, ""},
	} {
		doc, err := tree.ParseString(head + c.body + `</cellXfs>`)
		if err != nil {
			t.Fatal(err)
		}
		got, ok := Entries(doc.Root(), "xf")
		ids := ""
		for _, e := range got {
			v, _ := e.Attr("numFmtId")
			ids += v
		}
		if len(got) != c.n || ok != c.ok || ids != c.ids {
			t.Errorf("%s: %d entries %q, ok %v; want %d %q, %v", c.name, len(got), ids, ok, c.n, c.ids, c.ok)
		}
	}
}
