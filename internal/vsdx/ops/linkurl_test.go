package ops_test

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// linkTargetRows are the link targets of rulings F3, each with whether
// a plan may write it as a new address: http, https, mailto and tel;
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

// linkPlanErr applies plan text to path as an agent sends it: decoded
// by ops.ParsePlan (its faults returned together), then run, writing
// out.
func linkPlanErr(path, out, plan string) error {
	p, errs := ops.ParsePlan([]byte(plan))
	if len(errs) > 0 {
		return errs
	}
	_, err := apply.Run(path, p, apply.Options{Out: out})
	return err
}

// linkFault is the code and path of the first contract error in err.
func linkFault(err error) (string, string) {
	var es cli.Errors
	if errors.As(err, &es) && len(es) > 0 {
		return es[0].Code, es[0].Path
	}
	var e *cli.Error
	if errors.As(err, &e) {
		return e.Code, e.Path
	}
	return "", ""
}

// jsonText is s as a JSON string.
func jsonText(t *testing.T, s string) string {
	t.Helper()
	b, err := cli.Marshal(s)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestLinkTargetsNew: a new hyperlink address is written for http,
// https, mailto and tel, and refused for every other scheme, a target
// with no scheme and a control character, invalid_operation at the
// address: object.set (a shape that could hold it: when the op runs)
// and object.add (a new shape: with the plan) (rulings F3, R5).
func TestLinkTargetsNew(t *testing.T) {
	src := vsdxtest.Fixture(t, "v1-minimal")
	rows := append(linkTargetRows[:len(linkTargetRows):len(linkTargetRows)], struct {
		target string
		ok     bool
	}{"https://a/\u0085b", false})
	for _, r := range rows {
		a := jsonText(t, r.target)
		for _, plan := range []string{
			`{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":` + a + `}]}]}`,
			`{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"hyperlinks":[{"address":` + a + `}]}]}`,
		} {
			out := filepath.Join(t.TempDir(), "out.vsdx")
			err := linkPlanErr(src, out, plan)
			if r.ok {
				if err != nil {
					t.Errorf("%s: %v", plan, err)
				}
				continue
			}
			if code, path := linkFault(err); code != cli.CodeInvalidOperation || path != "ops[0].hyperlinks[0].address" {
				t.Errorf("%s: got %s at %s (%v), want invalid_operation at ops[0].hyperlinks[0].address", plan, code, path, err)
			}
			if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
				t.Errorf("%s: a refused plan wrote %s", plan, out)
			}
		}
	}
	if _, got := readLinks(t, src, "page0/s1"); got != "null" && got != "[]" {
		t.Fatalf("v1-minimal s1 has hyperlinks %s; the rows above assume none", got)
	}
}

// TestLinkTargetsStored: hyperlinks whose stored addresses are outside
// the list read as stored, and sent back unchanged write nothing; sent
// back with another description each address is kept (rulings R4);
// the same address on a new shape is new and refused.
func TestLinkTargetsStored(t *testing.T) {
	var rows strings.Builder
	rows.WriteString(`<Section N='Hyperlink'>`)
	for i, r := range linkTargetRows {
		rows.WriteString(`<Row N='Row_` + strconv.Itoa(i+1) + `'><Cell N='Description' V='d` + strconv.Itoa(i+1) + `'/><Cell N='Address' V='` + xmlscan.EscapeAttr(r.target, '\'') + `'/></Row>`)
	}
	rows.WriteString(`</Section>`)
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"<Section N='Character'>", rows.String() + "<Section N='Character'>"},
	})
	_, got := readLinks(t, src, "page0/s1")
	var links []struct {
		Address     string `json:"address"`
		Description string `json:"description"`
	}
	if err := json.Unmarshal([]byte(got), &links); err != nil {
		t.Fatal(err)
	}
	if len(links) != len(linkTargetRows) {
		t.Fatalf("read shows %s", got)
	}
	for i, l := range links {
		if l.Address != linkTargetRows[i].target {
			t.Errorf("hyperlinks[%d].address = %q, want %q as stored", i, l.Address, linkTargetRows[i].target)
		}
	}
	same := filepath.Join(t.TempDir(), "same.vsdx")
	if err := linkPlanErr(src, same, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":`+got+`}]}`); err != nil {
		t.Fatalf("send-back: %v", err)
	}
	if _, err := os.Stat(same); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("send-back wrote %s", same)
	}
	edited := strings.ReplaceAll(got, `"description":"d`, `"description":"edited d`)
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if err := linkPlanErr(src, out, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":`+edited+`}]}`); err != nil {
		t.Fatalf("new descriptions on the stored addresses: %v", err)
	}
	if _, back := readLinks(t, out, "page0/s1"); back != edited {
		t.Errorf("reads back %s, want %s", back, edited)
	}
	for _, r := range linkTargetRows {
		if r.ok {
			continue
		}
		plan := `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"hyperlinks":[{"address":` + jsonText(t, r.target) + `}]}]}`
		if code, path := linkFault(linkPlanErr(src, filepath.Join(t.TempDir(), "o.vsdx"), plan)); code != cli.CodeInvalidOperation || path != "ops[0].hyperlinks[0].address" {
			t.Errorf("stored %q on a new shape: got %s at %s", r.target, code, path)
		}
	}
}
