package main

import (
	"bytes"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// TestAmbiguousMatchesJSON (contract section 2, the ambiguous row):
// the errors object of an ambiguous refusal carries matches, the count,
// as the binary prints it, in both change modes.
func TestAmbiguousMatchesJSON(t *testing.T) {
	dir := t.TempDir()
	html, doc := filepath.Join(dir, "in.html"), filepath.Join(dir, "in.docx")
	if err := os.WriteFile(html, []byte("<p>ab ab ab</p>"), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := runCLI(t, "create", html, "-o", doc); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	_, read, _ := runCLI(t, "read", doc)
	m := regexp.MustCompile(`<p id=\\"([0-9A-F]{8})\\">ab ab ab`).FindStringSubmatch(read)
	if m == nil {
		t.Fatalf("no paragraph id in read: %s", read)
	}
	for _, mode := range []string{"track", "direct"} {
		plan := filepath.Join(t.TempDir(), "plan.json")
		text := `{"change_mode":"` + mode + `","author":"Ann","ops":[{"op":"text.replace","at":"` + m[1] + `","select":"ab","with":"x"}]}`
		if err := os.WriteFile(plan, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
		var out, errb bytes.Buffer
		code := run([]string{"apply", doc, plan, "-o", filepath.Join(t.TempDir(), "out.docx")}, &out, &errb, options())
		got := errb.String()
		if code == 0 || !strings.Contains(got, `"code":"ambiguous"`) || !strings.Contains(got, `"path":"ops[0].select"`) || !strings.Contains(got, `"matches":3`) {
			t.Errorf("%s: exit %d, stderr %s", mode, code, got)
		}
		_, _, errs := runCLI(t, "apply", doc, plan, "-o", filepath.Join(t.TempDir(), "out.docx"))
		if len(errs) != 1 || errs[0].Matches != 3 {
			t.Errorf("%s: %+v", mode, errs)
		}
	}
}
