package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestStoryNewEquationFormat: a new equation header.set writes takes the
// run formatting of the header's first equation, as paragraph.replace
// takes the paragraph's first, whether the header's paragraphs pair with
// the html's or are rebuilt; so the same plan always writes the same
// bytes.
func TestStoryNewEquationFormat(t *testing.T) {
	const ns = ` xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"`
	first := ""
	for _, v := range []string{"20", "22", "24", "26", "28", "30", "32", "34"} {
		first += `<w:p><w:r><w:t>s` + v + `</w:t></w:r><m:oMath` + ns + `><m:r><w:rPr><w:sz w:val="` + v + `"/></w:rPr><m:t>x</m:t></m:r></m:oMath></w:p>`
	}
	in := storyKeepDocx(t, first)
	res, err := read.Read(mustRead(t, in), "document", "", read.Options{Equation: viewOpt.Equation})
	if err != nil {
		t.Fatal(err)
	}
	markup, _ := res.Object()["markup"].(string)
	header := storyElement.FindStringSubmatch(markup)[4]
	const eq = `<equation display="inline">q</equation>`
	for name, html := range map[string]string{
		"paired":  strings.Replace(header, ">end<", ">end"+eq+"<", 1),
		"rebuilt": header + `<p>more` + eq + `</p>`,
	} {
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, in)
			r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", html)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Previewed {
				t.Errorf("%s %s: %s %+v", name, mode, r.Outcome, r.Diagnostic)
				continue
			}
			if _, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", html)), Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt}); err != nil {
				t.Fatal(err)
			}
			out := ""
			for p, body := range zipEntries(t, mustRead(t, path)) {
				if strings.HasPrefix(p, "word/header") {
					out += string(body)
				}
			}
			i := strings.Index(out, "q</m:t>")
			if i < 0 {
				t.Errorf("%s %s: no new equation:\n%s", name, mode, out)
				continue
			}
			if run := out[strings.LastIndex(out[:i], "<m:r>"):i]; !strings.Contains(run, `<w:sz w:val="20"/>`) {
				t.Errorf("%s %s: the new equation's run is %s, want the first equation's w:sz 20", name, mode, run)
			}
		}
	}
}
