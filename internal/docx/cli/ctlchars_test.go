package docxcli

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestControlCharactersRefused: a character XML 1.0 cannot store (C0
// controls but tab, line feed and carriage return; U+FFFE, U+FFFF) in
// a field that reaches the document's XML is refused before the
// document is opened, as invalid_operation at the field, with the
// character named. Before the check these came back as internal with
// no path (hunt2.md finding 4). U+000B, Word's vertical tab, has no
// meaning in the plan's text or HTML: a line break is <br>.
func TestControlCharactersRefused(t *testing.T) {
	dir := t.TempDir()
	src, blank, doc := filepath.Join(dir, "in.html"), filepath.Join(dir, "blank.docx"), filepath.Join(dir, "doc.docx")
	if err := os.WriteFile(src, []byte("<p>hello</p><p>other</p>"), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := runCLI(t, "create", src, "-o", blank); code != 0 {
		t.Fatalf("create: %+v", errs)
	}
	_, view, errs := runCLI(t, "read", blank)
	if errs != nil {
		t.Fatalf("read: %+v", errs)
	}
	m := regexp.MustCompile(`<p id=\\"([0-9A-F]{8})\\"`).FindAllStringSubmatch(view, -1)
	if len(m) != 2 {
		t.Fatalf("want two paragraph ids in %.300s", view)
	}
	para := m[0][1]
	// A comment on the second paragraph, so that comment.reply has a
	// target and the first paragraph has none.
	seed := filepath.Join(dir, "seed.json")
	if err := os.WriteFile(seed, []byte(`{"change_mode":"direct","author":"A","ops":[{"op":"comment.add","at":"`+m[1][1]+`","text":"c"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := runCLI(t, "apply", blank, seed, "-o", doc); code != 0 {
		t.Fatalf("seed comment: %+v", errs)
	}
	for _, c := range []struct{ plan, path, char string }{
		{`"change_mode":"direct","ops":[{"op":"paragraph.replace","at":"` + para + `","html":"<p>line\u000bbreak</p>"}]`, "ops[0].html", "U+000B"},
		{`"change_mode":"direct","ops":[{"op":"paragraph.replace","at":"` + para + `","html":"<p>a\uffffb</p>"}]`, "ops[0].html", "U+FFFF"},
		{`"change_mode":"direct","ops":[{"op":"paragraph.insert","at":"` + para + `","position":"after","html":"<p>a\u0001</p>"}]`, "ops[0].html", "U+0001"},
		{`"change_mode":"direct","ops":[{"op":"paragraph.insert","at":"` + para + `","position":"after","html":["<p>a</p>","<p>a\u000c</p>"]}]`, "ops[0].html[1]", "U+000C"},
		{`"change_mode":"direct","ops":[{"op":"header.set","at":"section:1","html":"<p>a\u0001</p>"}]`, "ops[0].html", "U+0001"},
		{`"change_mode":"direct","ops":[{"op":"footer.set","at":"section:1","html":"<p>a\u001f</p>"}]`, "ops[0].html", "U+001F"},
		{`"change_mode":"direct","ops":[{"op":"table.insert","at":"` + para + `","position":"after","rows":1,"columns":2,"cells":[["a","\u0001"]]}]`, "ops[0].cells[0][1]", "U+0001"},
		{`"change_mode":"direct","author":"A","ops":[{"op":"comment.add","at":"` + para + `","text":"a\u0001"}]`, "ops[0].text", "U+0001"},
		{`"change_mode":"direct","author":"A","ops":[{"op":"comment.reply","at":"comment:0","text":"a\u0008"}]`, "ops[0].text", "U+0008"},
		{`"change_mode":"direct","author":"A\u0001","ops":[{"op":"comment.add","at":"` + para + `","text":"a"}]`, "author", "U+0001"},
		{`"change_mode":"track","author":"A\u0000","ops":[{"op":"paragraph.replace","at":"` + para + `","html":"<p>x</p>"}]`, "author", "U+0000"},
	} {
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte("{"+c.plan+"}"), 0o600); err != nil {
			t.Fatal(err)
		}
		code, _, errs := runCLI(t, "apply", doc, plan, "--dry-run")
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path || !strings.Contains(errs[0].Message, c.char) {
			t.Errorf("%s: exit %d %+v, want one invalid_operation at %s naming %s", c.plan, code, errs, c.path, c.char)
		}
		// The plan alone is enough: the document is never opened.
		code, _, errs = runCLI(t, "apply", filepath.Join(dir, "missing.docx"), plan)
		if code != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path {
			t.Errorf("%s without the document: exit %d %+v", c.plan, code, errs)
		}
	}
	// create takes the HTML from a file: the same refusal, at html.
	for _, c := range []struct{ html, char string }{
		{"<p>a\x0bb</p>", "U+000B"},
		{"<p>a\x01b</p>", "U+0001"},
		{"<p>a￿b</p>", "U+FFFF"},
	} {
		src := filepath.Join(dir, "doc.html")
		if err := os.WriteFile(src, []byte(c.html), 0o600); err != nil {
			t.Fatal(err)
		}
		code, _, errs := runCLI(t, "create", src, "--dry-run")
		if code != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != "html" || !strings.Contains(errs[0].Message, c.char) {
			t.Errorf("create %q: exit %d %+v, want invalid_operation at html naming %s", c.html, code, errs, c.char)
		}
	}
}
