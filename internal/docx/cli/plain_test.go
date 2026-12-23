package docxcli

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestPlain: read --plain prints exactly the markup of its JSON and a line
// feed, in each view, and find --plain a line per match of its JSON, the
// text escaped so that it stays on it; the forms that are not text are
// refused at the flag.
func TestPlain(t *testing.T) {
	dir := t.TempDir()
	src, doc := filepath.Join(dir, "in.html"), filepath.Join(dir, "a.docx")
	html := "<p>one\tC:\\new</p><p>two<br>lines</p><table><tr><td>one &lt;b&gt;</td></tr></table>"
	if err := os.WriteFile(src, []byte(html), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := runCLI(t, "create", src, "-o", doc); code != 0 {
		t.Fatal(errs)
	}
	for _, view := range []string{"markup", "final", "original"} {
		var res struct{ Markup string }
		_, stdout, _ := runCLI(t, "read", doc, "--view", view)
		if err := json.Unmarshal([]byte(stdout), &res); err != nil {
			t.Fatal(err)
		}
		if _, plain, errs := runCLI(t, "read", doc, "--view", view, "--plain"); plain != res.Markup+"\n" {
			t.Errorf("%s: %q %v, want %q", view, plain, errs, res.Markup)
		}
	}
	var found struct {
		Matches []struct{ ID, Text string }
	}
	_, stdout, _ := runCLI(t, "find", doc, "")
	if err := json.Unmarshal([]byte(stdout), &found); err != nil {
		t.Fatal(err)
	}
	texts := []string{`one\tC:\\new`, `two\nlines`, `one <b>`, ``}
	if len(found.Matches) != len(texts) {
		t.Fatalf("matches: %+v", found.Matches)
	}
	want := ""
	for i, m := range found.Matches {
		want += m.ID + "\t" + texts[i] + "\n"
	}
	if _, plain, errs := runCLI(t, "find", doc, "", "--plain"); plain != want {
		t.Errorf("find: %q %v, want %q", plain, errs, want)
	}
	if code, plain, errs := runCLI(t, "find", doc, "absent", "--plain"); code != 0 || plain != "" {
		t.Errorf("no match: %d %q %v", code, plain, errs)
	}
	for _, args := range [][]string{
		{"read", doc, "--plain", "--kind", "styles"},
		{"read", doc, "--plain", "--pretty"},
		{"find", doc, "one", "--plain", "--pretty"},
	} {
		code, plain, errs := runCLI(t, args...)
		if code == 0 || plain != "" || len(errs) != 1 || errs[0].Code != cli.CodeUsage || errs[0].Path != "--plain" {
			t.Errorf("%v: %d %q %v", args, code, plain, errs)
		}
	}
}
