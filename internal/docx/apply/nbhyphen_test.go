package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestNoBreakHyphen: read shows a w:noBreakHyphen as U+2011; read's
// paragraph sent back keeps the element, and so does a rewrite of its
// run (an edit elsewhere in the paragraph); U+2011 in new html and in a
// text op's with is written as w:noBreakHyphen, never as text.
func TestNoBreakHyphen(t *testing.T) {
	m := checkSentBack(t, shyBody, "0000000A", "Hello wor\u00adld, non\u2011break.", "non\u2011break", `<w:noBreakHyphen/>`)
	in := writeDocx(t, shyBody)
	// noChar checks that got holds want w:noBreakHyphen outside tracked
	// deletions and U+2011 nowhere.
	noChar := func(name, mode, got string, want int) {
		t.Helper()
		if strings.Count(deleted.ReplaceAllString(got, ""), `<w:noBreakHyphen/>`) != want || strings.Contains(got, "\u2011") {
			t.Errorf("%s, %s: U+2011 not written as w:noBreakHyphen (want %d):\n%s", name, mode, want, got)
		}
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		out := filepath.Join(t.TempDir(), "out.docx")
		edited := strings.Replace(m, "Hello", "Hi", 1)
		if err := runPlan(in, out, mode, replaceOp("0000000A", edited)); err != nil {
			t.Fatal(err)
		}
		noChar("rewrite", mode, mainXML(t, out), 1)
		if got := findText(t, out, "0000000A"); mode == laws.Direct && got != "Hi wor\u00adld, non\u2011break." {
			t.Errorf("rewrite: find %q", got)
		}
		op := `[{"op":"paragraph.insert","at":"0000000B","position":"after","html":"co&#8209;op <b>re\u2011do</b>"}]`
		if err := runPlan(in, out, mode, op); err != nil {
			t.Fatal(err)
		}
		got := mainXML(t, out)
		noChar("paragraph.insert", mode, got, 3)
		if !strings.Contains(got, `<w:t>co</w:t><w:noBreakHyphen/><w:t xml:space="preserve">op </w:t></w:r>`) {
			t.Errorf("paragraph.insert, %s: U+2011 not in its run:\n%s", mode, got)
		}
		op = `[{"op":"text.replace","at":"0000000B","select":"plain","with":"pl\u2011ain"}]`
		if err := runPlan(in, out, mode, op); err != nil {
			t.Fatal(err)
		}
		got = mainXML(t, out)
		noChar("text.replace", mode, got, 2)
		if !strings.Contains(got, `<w:t>pl</w:t><w:noBreakHyphen/><w:t>ain</w:t>`) {
			t.Errorf("text.replace, %s: U+2011 not in its run:\n%s", mode, got)
		}
		if got := findText(t, out, "0000000B"); mode == laws.Direct && got != "pl\u2011ain" {
			t.Errorf("text.replace: find %q", got)
		}
	}
}
