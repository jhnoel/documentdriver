package docxcli

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

// TestCreateContents: create's contents count what read and find
// show in the body of the new document: its paragraphs, its tables by
// address, nested ones included, and its pictures; a dry run says the same.
func TestCreateContents(t *testing.T) {
	const png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
	table := "<table><tr><td>a</td><td><p>b</p><table><tr><td>c</td></tr></table></td></tr></table>"
	for name, html := range map[string]string{
		"text":     "<h1>One</h1><p>Two</p><ul><li>x</li><li>y</li></ul>",
		"tables":   "<p>One</p>" + table + table,
		"stories":  "<header><p>H</p></header><footer><p>F</p></footer><p>One</p>",
		"pictures": `<p>a <img src="` + png + `" alt="x" width="10"> b</p><table><tr><td><img src="` + png + `" alt="y"></td></tr></table>`,
	} {
		dir := t.TempDir()
		src, out := filepath.Join(dir, "in.html"), filepath.Join(dir, "out.docx")
		if err := os.WriteFile(src, []byte(html), 0o600); err != nil {
			t.Fatal(err)
		}
		var made, dry struct {
			Contents struct {
				Paragraphs int
				Tables     []string
				Figures    int
			}
		}
		for _, run := range []struct {
			args []string
			into any
		}{{[]string{"create", src, "--dry-run"}, &dry}, {[]string{"create", src, "-o", out}, &made}} {
			code, stdout, errs := runCLI(t, run.args...)
			if code != 0 {
				t.Fatalf("%s: %v", name, errs)
			}
			if err := json.Unmarshal([]byte(stdout), run.into); err != nil {
				t.Fatal(err)
			}
		}
		got := made.Contents
		if d := dry.Contents; d.Paragraphs != got.Paragraphs || !slices.Equal(d.Tables, got.Tables) || d.Figures != got.Figures {
			t.Errorf("%s: a dry run says %+v, create %+v", name, d, got)
		}
		_, stdout, _ := runCLI(t, "find", out, "")
		var found struct{ Matches []struct{ Story string } }
		if err := json.Unmarshal([]byte(stdout), &found); err != nil {
			t.Fatal(err)
		}
		body := 0
		for _, m := range found.Matches {
			if m.Story == "" {
				body++
			}
		}
		_, stdout, _ = runCLI(t, "read", out)
		var doc struct {
			Markup string
			Tables []struct{ ID string }
		}
		if err := json.Unmarshal([]byte(stdout), &doc); err != nil {
			t.Fatal(err)
		}
		tables := []string{}
		for _, table := range doc.Tables {
			tables = append(tables, table.ID)
		}
		figures := strings.Count(doc.Markup, "<img ")
		if got.Paragraphs != body || got.Tables == nil || !slices.Equal(got.Tables, tables) || got.Figures != figures {
			t.Errorf("%s: contents %+v; read shows %d paragraphs, tables %v, %d pictures", name, got, body, tables, figures)
		}
	}
}
