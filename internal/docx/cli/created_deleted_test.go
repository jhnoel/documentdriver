package docxcli

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// helloDocx creates a one-paragraph document with docx create and
// returns its path.
func helloDocx(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	html := filepath.Join(dir, "in.html")
	if err := os.WriteFile(html, []byte("<p>Hello</p>"), 0o600); err != nil {
		t.Fatal(err)
	}
	doc := filepath.Join(dir, "in.docx")
	if code, _, errs := runCLI(t, "create", html, "-o", doc); code != cli.ExitOK {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	return doc
}

// firstParagraph returns the id of the first paragraph docx read shows.
func firstParagraph(t *testing.T, doc string) string {
	t.Helper()
	code, out, errs := runCLI(t, "read", doc)
	if code != cli.ExitOK {
		t.Fatalf("read: exit %d %+v", code, errs)
	}
	m := regexp.MustCompile(`<p id=\\"([0-9A-F]{8})\\"`).FindStringSubmatch(out)
	if m == nil {
		t.Fatalf("read shows no paragraph: %s", out)
	}
	return m[1]
}

// TestAliasesAfterDelete checks hunt2 finding 8 through the command
// line: aliases maps only names whose address still exists when the
// plan ends (an alias to what a later op deleted leaves it, with the
// paragraphs of a deleted table), and a row or column insertion's
// alias is reported as the addresses a plan gives it: each inserted
// row ("r/row:1"), or each inserted cell of a column insertion.
func TestAliasesAfterDelete(t *testing.T) {
	for _, tc := range []struct {
		name, ops string
		want      map[string]string
	}{
		{name: "table made and deleted",
			ops:  `{"op":"table.insert","at":"00000001","position":"after","rows":2,"columns":2,"as":"t"},{"op":"table.delete","at":"$t"}`,
			want: map[string]string{}},
		{name: "paragraph made and deleted",
			ops:  `{"op":"paragraph.insert","at":"00000001","position":"after","html":"<p>x</p>","as":"p"},{"op":"paragraph.delete","at":["$p"]}`,
			want: map[string]string{}},
		{name: "row insert",
			ops:  `{"op":"table.insert","at":"00000001","position":"after","rows":2,"columns":1,"as":"t"},{"op":"row.insert","at":"$t/row:1","position":"after","count":2,"as":"r"}`,
			want: map[string]string{"t": "table:1", "t_r1c1": "*", "t_r2c1": "*", "r/row:1": "table:1/row:2", "r/row:2": "table:1/row:3", "r_r1c1": "*", "r_r2c1": "*"}},
		{name: "row insert, one deleted",
			ops: `{"op":"table.insert","at":"00000001","position":"after","rows":1,"columns":1,"as":"t"},{"op":"row.insert","at":"$t/row:1","position":"before","count":2,"as":"r"},` +
				`{"op":"row.delete","at":"$r/row:1","count":1}`,
			want: map[string]string{"t": "table:1", "t_r1c1": "*", "r/row:2": "table:1/row:1", "r_r2c1": "*"}},
		{name: "column insert",
			ops:  `{"op":"table.insert","at":"00000001","position":"after","rows":2,"columns":1,"as":"t"},{"op":"column.insert","at":"$t/column:1","position":"after","count":1,"as":"c"}`,
			want: map[string]string{"t": "table:1", "t_r1c1": "*", "t_r2c1": "*", "c/row:1/cell:1": "table:1/row:1/cell:2", "c/row:2/cell:1": "table:1/row:2/cell:2", "c_r1c1": "*", "c_r2c1": "*"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			doc := helloDocx(t)
			id := firstParagraph(t, doc)
			code, res, errs := applyPlan(t, doc, `{"change_mode":"direct","ops":[`+strings.ReplaceAll(tc.ops, "00000001", id)+`]}`, "--dry-run")
			if code != 0 {
				t.Fatalf("exit %d %+v", code, errs)
			}
			got, _ := res["aliases"].(map[string]any)
			if len(got) != len(tc.want) {
				t.Errorf("aliases = %v, want %v", got, tc.want)
			}
			for k, v := range tc.want {
				g, ok := got[k].(string)
				if !ok || v != "*" && g != v {
					t.Errorf("aliases[%s] = %v, want %s (all: %v)", k, got[k], v, got)
				}
			}
		})
	}
}
