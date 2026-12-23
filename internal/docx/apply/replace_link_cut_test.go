package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestReplaceCutsLink: text the html has out of a link, between two
// pieces kept in it, cuts the link there, so neither the text nor a link
// of its own ends up inside it. A cut has no tracked form, and a wrapper
// inside the link that holds both pieces is not cut: both are refused.
func TestReplaceCutsLink(t *testing.T) {
	const open, end = `<w:hyperlink w:anchor="B">`, `</w:hyperlink>`
	eq := func(s string) string {
		return `<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>` + s + `</m:t></m:r></m:oMath>`
	}
	ref := func(n, s string) string {
		return `<equation display="inline" data-ref="00000002/equation:` + n + `">` + s + `</equation>`
	}
	equations := open + keptRun("aa ") + eq("x") + keptRun(" bb ") + eq("y") + keptRun(" cc") + end
	symbols := open + symbolRun + keptRun("bb ") + symbolRun + end
	tag := func(s string) string { return `<w:smartTag w:element="e">` + s + `</w:smartTag>` }
	inTag := open + tag(eq("x")+keptRun("bb ")+eq("y")) + end
	x, y := ref("1", "x"), ref("2", "y")
	readsAsSent(t, "before kept text", open+eq("x")+keptRun("old ")+`<w:r><w:rPr><w:b/></w:rPr><w:t>keep</w:t></w:r>`+end+keptRun(" tail"),
		`<a href="#B">`+x+`</a>n1 <a href="#B">l1 <b>keep</b></a> tail`)
	for _, c := range []struct{ name, content, html, direct string }{
		{"another link", equations, `<a href="#B">` + x + `</a><a href="#C">lc </a><a href="#B">` + y + `</a>`, ""},
		{"no link", equations, `<a href="#B">` + x + `</a>n1 <a href="#B">` + y + `</a>`, ""},
		{"linked text on both sides", equations, `<a href="#B">` + x + `l1 </a>n1 <a href="#B">l2 ` + y + `</a>`, ""},
		{"symbols", symbols, `<a href="#B">` + symbolRef("1") + `</a>n1 <a href="#B">` + symbolRef("2") + `</a>`, ""},
		{"three pieces", open + eq("x") + eq("y") + symbolRun + end,
			`<a href="#B">` + x + `</a>n1 <a href="#B">` + y + `</a><a href="#C">lc</a><a href="#B">` + symbolRef("1") + `</a>`, ""},
		{"a wrapper with one of them", open + eq("x") + tag(eq("y")) + end, `<a href="#B">` + x + `</a>n1 <a href="#B">` + y + `</a>`, ""},
		{"a wrapper with both", inTag, `<a href="#B">` + x + `</a>n1 <a href="#B">` + y + `</a>`, "operation_failed"},
	} {
		src := writeDocx(t, `<w:p w14:paraId="00000002">`+c.content+`</w:p>`)
		for _, mode := range []string{laws.Direct, laws.Track} {
			want := c.direct
			if mode == laws.Track && want == "" {
				want = "refused_in_mode"
			}
			out := laws.Private(t, src)
			r, err := runText(out, opsText(t, out, mode, replaceOp("00000002", c.html)), Options{Commit: true, View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if want != "" {
				if r.Outcome != Rejected || r.Diagnostic.Code != want {
					t.Errorf("%s %s: %s %+v, want %s", c.name, mode, r.Outcome, r.Diagnostic, want)
				}
				continue
			}
			if r.Outcome != Committed {
				t.Errorf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
				continue
			}
			if _, els := paragraphElements(readMarkup(t, out)); !strings.Contains(els["00000002"], c.html) {
				t.Errorf("%s: reads\n%s\nwant\n%s", c.name, els["00000002"], c.html)
			}
		}
	}
}
