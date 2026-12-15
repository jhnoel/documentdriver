package apply

import (
	"encoding/json"
	"strings"
	"testing"
)

// TestReplaceLiteralTabIdentity: a tab character inside w:t (as in
// LibreOffice's ooxmlimport/xml_space.docx) is a tab, as read shows it
// and as the HTML sends it back (hunt6 #11). read's own paragraph sent
// back through paragraph.replace writes nothing, in either mode; a
// tracked edit beside the tabs leaves the w:t tabs that do not change as
// they are and records only the changed word. (A direct edit rewrites
// the run it changes, as it does in any paragraph; its tabs are then
// w:tab, which read shows the same.)
func TestReplaceLiteralTabIdentity(t *testing.T) {
	const body = `<w:p w14:paraId="0000000A"><w:r><w:t xml:space="preserve">` + "\tA\t\tline with\tspace " + `</w:t>` +
		`<w:br w:type="textWrapping"/><w:t>` + "\tB\tend" + `</w:t></w:r></w:p>`
	replace := func(html string) string {
		h, err := json.Marshal(html)
		if err != nil {
			t.Fatal(err)
		}
		return `[{"op":"paragraph.replace","at":"0000000A","html":` + string(h) + `}]`
	}
	src := writeDocx(t, body)
	p := anchorPara(t, readMarkup(t, src), "0000000A")
	if !strings.Contains(p, "\tA\t\tline with\tspace ") {
		t.Fatalf("read does not show the w:t tabs as tab characters: %q", p)
	}
	for _, mode := range []string{"direct", "track"} {
		path := writeDocx(t, body)
		c := commit(t, path, opsText(t, path, mode, replace(p)))
		if c.Outcome != Committed || len(c.Parts) != 0 || len(c.Changed) != 0 {
			t.Errorf("%s identity: %s parts %v changed %v %+v\n%s", mode, c.Outcome, c.Parts, c.Changed, c.Diagnostic, mainXML(t, path))
		}
	}
	edited := strings.Replace(p, "end", "stop", 1)
	path := writeDocx(t, body)
	c := commit(t, path, opsText(t, path, "track", replace(edited)))
	if c.Outcome != Committed {
		t.Fatalf("track edit: %+v", c.Diagnostic)
	}
	got := mainXML(t, path)
	if !strings.Contains(got, "\tA\t\tline with\tspace ") || strings.Contains(got, "<w:tab/>") {
		t.Errorf("track edit: the unchanged w:t tabs were rewritten: %s", got)
	}
	after := anchorPara(t, readMarkup(t, path), "0000000A")
	if !strings.Contains(after, `<del data-revision="1" data-author="Ann">end</del><ins data-revision="2" data-author="Ann">stop</ins>`) {
		t.Errorf("track edit: not only the changed word revised: %q", after)
	}
	direct := writeDocx(t, body)
	if c := commit(t, direct, opsText(t, direct, "direct", replace(edited))); c.Outcome != Committed {
		t.Fatalf("direct edit: %+v", c.Diagnostic)
	}
	tabs := strings.NewReplacer(`<span data-tab="true">`+"\t"+`</span>`, "\t")
	if got := tabs.Replace(anchorPara(t, readMarkup(t, direct), "0000000A")); got != edited {
		t.Errorf("direct edit reads %q (a w:tab as a tab), want %q", got, edited)
	}
}
