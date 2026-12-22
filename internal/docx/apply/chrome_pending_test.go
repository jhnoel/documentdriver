package apply

import (
	"strings"
	"testing"
)

// headerDoc writes a document whose one section refers to a header of
// the given kind holding body, with a settings part when settings is not
// empty, and returns its path.
func headerDoc(t *testing.T, kind, body, settings string) string {
	t.Helper()
	const (
		types = `application/vnd.openxmlformats-officedocument.wordprocessingml.`
		rels  = `http://schemas.openxmlformats.org/officeDocument/2006/relationships/`
	)
	entries := zipEntries(t, mustRead(t, writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>x</w:t></w:r></w:p>`)))
	replace := func(part, old, text string) {
		entries[part] = []byte(strings.Replace(string(entries[part]), old, text+old, 1))
	}
	override := `<Override PartName="/word/header1.xml" ContentType="` + types + `header+xml"/>`
	refs := `<Relationship Id="rId1" Type="` + rels + `header" Target="header1.xml"/>`
	if settings != "" {
		override += `<Override PartName="/word/settings.xml" ContentType="` + types + `settings+xml"/>`
		refs += `<Relationship Id="rId2" Type="` + rels + `settings" Target="settings.xml"/>`
		entries["word/settings.xml"] = []byte(settings)
	}
	replace("[Content_Types].xml", "</Types>", override)
	entries["word/_rels/document.xml.rels"] = []byte(`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` + refs + `</Relationships>`)
	entries["word/header1.xml"] = []byte(`<w:hdr` + nsDecl + `>` + body + `</w:hdr>`)
	doc := string(entries["word/document.xml"])
	entries["word/document.xml"] = []byte(strings.Replace(doc, `<w:sectPr/>`,
		`<w:sectPr><w:headerReference xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" w:type="`+kind+`" r:id="rId1"/></w:sectPr>`, 1))
	return writeEntries(t, entries)
}

// pendingHeader is a header paragraph whose alignment author changed.
func pendingHeader(author string) string {
	return `<w:p w14:paraId="0000AAAA"><w:pPr><w:jc w:val="right"/><w:pPrChange w:id="1" w:author="` + author + `" w:date="2020-01-01T00:00:00Z"><w:pPr/></w:pPrChange></w:pPr><w:r><w:t>old</w:t></w:r></w:p>`
}

// TestHeaderSetPendingChange: a story laid out anew gives its last
// paragraph the new properties. Another author's pending change of others
// there refuses the operation at html in both modes; the same properties,
// and the author's own pending change, do not.
func TestHeaderSetPendingChange(t *testing.T) {
	set := func(align string) string {
		p := `<p style=\"text-align:` + align + `\">`
		return `{"op":"header.set","at":"section:1","html":"` + p + `one</p>` + p + `two</p>"}`
	}
	for _, mode := range []string{"track", "direct"} {
		for _, c := range []struct{ author, align, refused string }{
			{"Bob", "center", "operation_failed ops[0].html"},
			{"Bob", "right", ""},
			{"Ann", "center", ""},
		} {
			path := headerDoc(t, "default", pendingHeader(c.author), "")
			_, refused, msg := contractRun(t, path, mode, set(c.align))
			if refused != c.refused {
				t.Errorf("%s, %s's change, %s: refused %q (%s), want %q", mode, c.author, c.align, refused, msg, c.refused)
				continue
			}
			got := string(zipEntries(t, mustRead(t, path))["word/header1.xml"])
			if want := `<w:jc w:val="` + c.align + `"/>`; refused == "" && strings.Count(got, want) != 2 {
				t.Errorf("%s, %s's change: not both paragraphs hold %s:\n%s", mode, c.author, want, got)
			}
		}
	}
}

// TestDeleteEvenHeaderDamagedSettings: a settings part that does not
// parse stops neither the deletion of the last even-page header nor the
// save, and stays as it was.
func TestDeleteEvenHeaderDamagedSettings(t *testing.T) {
	path := headerDoc(t, "even", `<w:p w14:paraId="0000AAAA"/>`, "<w:settings")
	if _, refused, msg := contractRun(t, path, "direct", `{"op":"header.delete","at":"section:1","kind":"even"}`); refused != "" {
		t.Fatalf("%s: %s", refused, msg)
	}
	if got := mainXML(t, path); strings.Contains(got, "headerReference") {
		t.Errorf("the reference is left: %s", got)
	}
	if got := string(zipEntries(t, mustRead(t, path))["word/settings.xml"]); got != "<w:settings" {
		t.Errorf("the settings part changed: %s", got)
	}
}
