package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestInsertInCustomXML: a paragraph goes in beside one that custom XML
// (a block w:customXml) holds, in the custom XML and nothing else
// changed: in the body, nested, in a cell and in a content control,
// before and after, in both modes; rejecting it gives the input back.
func TestInsertInCustomXML(t *testing.T) {
	const (
		open = `<w:customXml w:uri="urn:x" w:element="e">`
		end  = `</w:customXml>`
		one  = `<w:p w14:paraId="0000000A"><w:r><w:t>one</w:t></w:r></w:p>`
		tail = `<w:p w14:paraId="0000000B"><w:r><w:t>tail</w:t></w:r></w:p>`
	)
	for _, c := range []struct{ name, before, after string }{
		{"body", open, end + tail},
		{"with properties", open + `<w:customXmlPr><w:placeholder w:val="p"/></w:customXmlPr>`, end + tail},
		{"nested", open + open, end + end + tail},
		{"cell", `<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid><w:tr><w:tc><w:tcPr/>` + open, end + `</w:tc></w:tr></w:tbl>` + tail},
		{"content control", `<w:sdt><w:sdtPr/><w:sdtContent>` + open, end + `</w:sdtContent></w:sdt>` + tail},
	} {
		src := writeDocx(t, c.before+one+c.after)
		input := mainXML(t, src)
		for _, position := range []string{"before", "after"} {
			want := []string{c.before + one, c.after}
			if position == "before" {
				want = []string{c.before, one + c.after}
			}
			for _, mode := range []string{laws.Direct, laws.Track} {
				out := filepath.Join(t.TempDir(), "out.docx")
				spec := `[{"op":"paragraph.insert","at":"0000000A","position":"` + position + `","html":"<p>new</p>"}]`
				if err := runPlan(src, out, mode, spec); err != nil {
					t.Errorf("%s %s %s: %v", c.name, position, mode, err)
					continue
				}
				got := mainXML(t, out)
				at := strings.Index(got, want[0])
				if at < 0 || !strings.Contains(got[at+len(want[0]):], "<w:t>new</w:t></w:r>") ||
					!strings.Contains(got, `</w:p>`+want[1]) || strings.Count(got, "<w:p ") != 3 {
					t.Errorf("%s %s %s: %s", c.name, position, mode, got)
				}
				if mode == laws.Track {
					back := filepath.Join(t.TempDir(), "back.docx")
					if err := settleFile(out, back, false); err != nil {
						t.Fatal(err)
					}
					if got := mainXML(t, back); got != input {
						t.Errorf("%s %s: rejected: %s", c.name, position, got)
					}
				}
			}
		}
	}
}

// TestInsertInHeaderCustomXML is TestInsertInCustomXML in a header.
func TestInsertInHeaderCustomXML(t *testing.T) {
	const open = `<w:customXml w:element="e">`
	src := headerDoc(t, "default", open+`<w:p w14:paraId="0000000C"><w:r><w:t>head</w:t></w:r></w:p></w:customXml>`, "")
	for _, mode := range []string{laws.Direct, laws.Track} {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(src, out, mode, `[{"op":"paragraph.insert","at":"0000000C","position":"after","html":"<p>new</p>"}]`); err != nil {
			t.Errorf("header %s: %v", mode, err)
			continue
		}
		if mode == laws.Track {
			out = settled(t, out)
		}
		got := string(zipEntries(t, mustRead(t, out))["word/header1.xml"])
		if !strings.Contains(got, `head</w:t></w:r></w:p><w:p`) || !strings.Contains(got, `new</w:t></w:r></w:p></w:customXml>`) {
			t.Errorf("header %s: %s", mode, got)
		}
	}
}
