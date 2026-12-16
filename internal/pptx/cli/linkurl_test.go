package pptxcli

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// linkTargetRows are the link targets of rulings F3, each with whether
// a plan may write it as a new target: http, https, mailto and tel;
// every other scheme and every target with no scheme (relative, drive
// or UNC path) is refused (owner decision 2026-12-15).
var linkTargetRows = []struct {
	target string
	ok     bool
}{
	{"https://a/", true},
	{"mailto:a@b", true},
	{"tel:1", true},
	{"javascript:x", false},
	{"data:x", false},
	{"file:///x", false},
	{"vbscript:x", false},
	{`C:\x`, false},
	{`\\srv\x`, false},
	{"../sibling.vsdx", false},
	{"sibling.docx", false},
}

// storedLinksDeck is the minimal deck with slide1's shape s3 holding
// one run per row of linkTargetRows, each a click hyperlink to the
// row's target through its own external relationship.
func storedLinksDeck(t *testing.T) string {
	t.Helper()
	dir := filepath.Join(testdeck.Root(), "testdata", "decks", "minimal", "ppt", "slides")
	slide, err := os.ReadFile(filepath.Join(dir, "slide1.xml")) //nolint:gosec // test fixture
	if err != nil {
		t.Fatal(err)
	}
	rels, err := os.ReadFile(filepath.Join(dir, "_rels", "slide1.xml.rels")) //nolint:gosec // test fixture
	if err != nil {
		t.Fatal(err)
	}
	var runs, rs strings.Builder
	for i, r := range linkTargetRows {
		id := "rIdH" + strconv.Itoa(i+1)
		runs.WriteString(`<a:r><a:rPr lang="en-US"><a:hlinkClick r:id="` + id + `"/></a:rPr><a:t>l` + strconv.Itoa(i+1) + `</a:t></a:r>`)
		rs.WriteString(`<Relationship Id="` + id + `" Type="` + ctypes.RelHyperlink + `" Target="` + xmlscan.EscapeAttr(r.target, '"') + `" TargetMode="External"/>`)
	}
	old := `<a:p><a:r><a:rPr lang="en-US"/><a:t>Database &amp; cache</a:t></a:r></a:p>`
	if !strings.Contains(string(slide), old) {
		t.Fatal("the minimal deck's s3 changed")
	}
	s := strings.Replace(string(slide), old, `<a:p>`+runs.String()+`</a:p>`, 1)
	rl := strings.Replace(string(rels), "</Relationships>", rs.String()+"</Relationships>", 1)
	return testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": []byte(s), "ppt/slides/_rels/slide1.xml.rels": []byte(rl)})
}

// applyLinkPlan writes ops as a plan and applies it to deck with the extra
// arguments, returning the exit code, stdout and the errors.
func applyLinkPlan(t *testing.T, deck, ops string, extra ...string) (int, string, []cli.Error) {
	t.Helper()
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[`+ops+`]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	args := append([]string{"apply", deck, plan}, extra...)
	code, errs := runErr(t, args...)
	if code != 0 {
		return code, "", errs
	}
	return 0, runOK(t, args...), nil
}

// TestLinkTargetsNew: text.set writes a new link to an http, https,
// mailto or tel URL, and refuses every other scheme, a target with no
// scheme and a control character, invalid_operation at ops[0].html
// (rulings F3).
func TestLinkTargetsNew(t *testing.T) {
	deck := testdeck.MinimalWith(t, nil)
	rows := append(linkTargetRows[:len(linkTargetRows):len(linkTargetRows)], struct {
		target string
		ok     bool
	}{"https://a/\u0085b", false})
	for _, r := range rows {
		html, err := cli.Marshal(`<p><a href="` + xmlscan.EscapeAttr(r.target, '"') + `">x</a></p>`)
		if err != nil {
			t.Fatal(err)
		}
		code, _, errs := applyLinkPlan(t, deck, `{"op":"text.set","at":"slide1/s2","html":`+string(html)+`}`, "--dry-run")
		switch {
		case r.ok && code != 0:
			t.Errorf("%q refused: %+v", r.target, errs)
		case !r.ok && (code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != "ops[0].html"):
			t.Errorf("%q: exit %d %+v, want invalid_operation at ops[0].html", r.target, code, errs)
		}
	}
}

// TestLinkTargetsStored: a run whose stored link target is outside the
// list reads with the target as stored, and the text body sent back
// unchanged, or with its text changed, keeps it (rulings R4): the
// unchanged one writes nothing. The same target on another shape is new
// and refused.
func TestLinkTargetsStored(t *testing.T) {
	deck := storedLinksDeck(t)
	var view struct {
		Objects []struct {
			ID   string `json:"id"`
			HTML string `json:"html"`
		} `json:"objects"`
	}
	if err := json.Unmarshal([]byte(runOK(t, "read", deck, "--slide", "slide1")), &view); err != nil {
		t.Fatal(err)
	}
	html := ""
	for _, o := range view.Objects {
		if o.ID == "slide1/s3" {
			html = o.HTML
		}
	}
	for _, r := range linkTargetRows {
		if !strings.Contains(html, `href="`+xmlscan.EscapeAttr(r.target, '"')+`"`) {
			t.Errorf("read does not show %q as stored: %s", r.target, html)
		}
	}
	h, err := cli.Marshal(html)
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(t.TempDir(), "out.pptx")
	code, stdout, errs := applyLinkPlan(t, deck, `{"op":"text.set","at":"slide1/s3","html":`+string(h)+`}`, "--out", out)
	if code != 0 {
		t.Fatalf("send-back refused: %+v", errs)
	}
	var res struct {
		Saved string   `json:"saved"`
		Parts []string `json:"parts"`
	}
	if err := json.Unmarshal([]byte(stdout), &res); err != nil {
		t.Fatal(err)
	}
	if res.Saved != "" || len(res.Parts) != 0 {
		t.Errorf("send-back wrote %s %v", res.Saved, res.Parts)
	}
	edited, err := cli.Marshal(strings.ReplaceAll(html, ">l", ">edited l"))
	if err != nil {
		t.Fatal(err)
	}
	if code, _, errs := applyLinkPlan(t, deck, `{"op":"text.set","at":"slide1/s3","html":`+string(edited)+`}`, "--dry-run"); code != 0 {
		t.Errorf("an edit keeping the stored links refused: %+v", errs)
	}
	for _, r := range linkTargetRows {
		if r.ok {
			continue
		}
		moved, err := cli.Marshal(`<p><a href="` + xmlscan.EscapeAttr(r.target, '"') + `">x</a></p>`)
		if err != nil {
			t.Fatal(err)
		}
		code, _, errs := applyLinkPlan(t, deck, `{"op":"text.set","at":"slide1/s2","html":`+string(moved)+`}`, "--dry-run")
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != "ops[0].html" {
			t.Errorf("stored %q on another shape: exit %d %+v, want invalid_operation at ops[0].html", r.target, code, errs)
		}
	}
}
