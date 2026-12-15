package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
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

// storedLinksBook is a workbook whose Budget sheet stores one URL link
// per row of linkTargetRows, on A1, A2, ... in order.
func storedLinksBook() xlsxtest.Book {
	var tail strings.Builder
	var rels []string
	tail.WriteString("<hyperlinks>")
	for i, r := range linkTargetRows {
		n := strconv.Itoa(i + 1)
		tail.WriteString(`<hyperlink ref="A` + n + `" r:id="rIdT` + n + `"/>`)
		rels = append(rels, `<Relationship Id="rIdT`+n+`" Type="`+ctypes.RelHyperlink+`" Target="`+xmlscan.EscapeAttr(r.target, '"')+`" TargetMode="External"/>`)
	}
	tail.WriteString("</hyperlinks>")
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Budget", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, Tail: tail.String(), Rels: rels}}}
}

// TestLinkTargetsNew: a new url (on a cell with no link) is written
// for http, https, mailto and tel, and refused, invalid_operation at
// ops[0].url, for every other scheme, a target with no scheme and a
// control character (rulings F3).
func TestLinkTargetsNew(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, hlBook())
		rows := append(linkTargetRows[:len(linkTargetRows):len(linkTargetRows)], struct {
			target string
			ok     bool
		}{"https://a/\x01b", false})
		for _, r := range rows {
			t.Run(r.target, func(t *testing.T) {
				out := filepath.Join(t.TempDir(), "out.xlsx")
				err := runLinkJSON(in, out, &ops.RangeSetHyperlink{At: ops.AtRange("Budget!H9"), URL: ops.Ptr(r.target)})
				if r.ok {
					if err != nil {
						t.Fatalf("refused: %v", err)
					}
					data, err := os.ReadFile(out) //nolint:gosec // test output
					if err != nil {
						t.Fatal(err)
					}
					if got := linksOf(t, data, "Budget!H9"); !strings.Contains(got, `"url":`+jsonString(r.target)) {
						t.Errorf("reads back %s", got)
					}
					return
				}
				if code, path := errCodePath(err); code != cli.CodeInvalidOperation || path != "ops[0].url" {
					t.Errorf("got %s at %s (%v), want invalid_operation at ops[0].url", code, path, err)
				}
			})
		}
	})
}

// TestLinkTargetsStored: a link whose stored target is outside the
// list reads as stored, and sent back unchanged, alone or with a new
// display text, is kept (rulings R4); the same target on another cell
// is new and refused.
func TestLinkTargetsStored(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, storedLinksBook())
		c, err := read.Cells(before, read.CellsRequest{Range: "Budget!A1:A20"}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		if len(c.Hyperlinks) != len(linkTargetRows) {
			t.Fatalf("read shows %d links, want %d", len(c.Hyperlinks), len(linkTargetRows))
		}
		var back []ops.Spec
		for i, h := range c.Hyperlinks {
			if h.URL != linkTargetRows[i].target {
				t.Errorf("%s reads url %q, want %q as stored", h.At, h.URL, linkTargetRows[i].target)
			}
			back = append(back, sendBack(h))
		}
		out := filepath.Join(t.TempDir(), "same.xlsx")
		if err := runLinkJSON(in, out, back...); err != nil {
			t.Fatalf("send-back refused: %v", err)
		}
		if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
			t.Error("send-back wrote a file")
		}
		for i, h := range c.Hyperlinks {
			if linkTargetRows[i].ok {
				continue
			}
			o := sendBack(h)
			o.Display = ops.Ptr("kept")
			if err := runLinkJSON(in, "", o); err != nil {
				t.Errorf("%s: a new display on the stored %q: %v", h.At, h.URL, err)
			}
			moved := sendBack(h)
			moved.At = ops.AtRange("Budget!C1")
			err := runLinkJSON(in, "", moved)
			if code, path := errCodePath(err); code != cli.CodeInvalidOperation || path != "ops[0].url" {
				t.Errorf("%q on a new cell: got %s at %s (%v), want invalid_operation at ops[0].url", h.URL, code, path, err)
			}
		}
	})
}

// runLinkJSON applies the range.set_hyperlink specs to in as an agent
// sends them: as plan JSON, decoded and checked by ops.ParsePlan, then
// run, writing out (a dry run when out is "").
func runLinkJSON(in, out string, specs ...ops.Spec) error {
	var b strings.Builder
	b.WriteString(`{"ops":[`)
	for i, s := range specs {
		o, ok := s.(*ops.RangeSetHyperlink)
		if !ok {
			return errors.New("runLinkJSON takes range.set_hyperlink only")
		}
		if i > 0 {
			b.WriteString(",")
		}
		b.WriteString(`{"op":"range.set_hyperlink","at":` + jsonString(o.At.Raw))
		for _, f := range []struct {
			k string
			v *string
		}{{"url", o.URL}, {"location", o.Location}, {"display", o.Display}, {"tooltip", o.Tooltip}} {
			if f.v != nil {
				b.WriteString(`,"` + f.k + `":` + jsonString(*f.v))
			}
		}
		b.WriteString("}")
	}
	b.WriteString("]}")
	p, errs := ops.ParsePlan([]byte(b.String()))
	if len(errs) > 0 {
		return errs
	}
	_, err := Run(in, p, Options{Out: out, DryRun: out == ""})
	return err
}

// jsonString is s as a JSON string, as read writes it.
func jsonString(s string) string {
	b, err := cli.Marshal(s)
	if err != nil {
		return ""
	}
	return string(b)
}
