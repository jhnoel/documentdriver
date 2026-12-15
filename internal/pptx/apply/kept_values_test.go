package apply

import (
	"bytes"
	"errors"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestOutOfRangeValueSentBack holds the round trip of docs/contract.md
// section 7 ("read never writes markup that apply refuses") for a text
// property the file stores outside its schema type's range, a defect of
// the input (section 10): read shows it, text.set with read's html
// writes nothing, an edit elsewhere in the paragraph keeps the stored
// value byte for byte, and the value is still refused
// (invalid_operation at ops[0].html) where the text does not hold it.
func TestOutOfRangeValueSentBack(t *testing.T) {
	src := slideSource(t)
	const anchor = `<a:p><a:r><a:rPr lang="en-US" b="1"/>`
	if !bytes.Contains(src, []byte(anchor)) {
		t.Fatalf("the fixture lacks %s", anchor)
	}
	for _, c := range []struct {
		name, pPr, rPr, stored, shown, fresh string
	}{
		{"bullet percent", `<a:pPr><a:buSzPct val="10000"/></a:pPr>`, ``, `val="10000"`,
			`data-bu-size="10%"`, `<p data-bu-size="10%">x</p>`},
		{"bullet points", `<a:pPr><a:buSzPts val="50"/></a:pPr>`, ``, `val="50"`,
			`data-bu-size="0.5pt"`, `<p data-bu-size="0.5pt">x</p>`},
		{"line spacing", `<a:pPr><a:lnSpc><a:spcPct val="99000000"/></a:lnSpc></a:pPr>`, ``, `val="99000000"`,
			`line-height:99000%`, `<p style="line-height:99000%">x</p>`},
		{"space before", `<a:pPr><a:spcBef><a:spcPts val="-5"/></a:spcBef></a:pPr>`, ``, `val="-5"`,
			`margin-top:-0.05pt`, `<p style="margin-top:-0.05pt">x</p>`},
		{"left margin", `<a:pPr marL="-12700"/>`, ``, `marL="-12700"`,
			`margin-left:-1pt`, `<p style="margin-left:-1pt">x</p>`},
		{"indent", `<a:pPr indent="-99999800"/>`, ``, `indent="-99999800"`,
			`text-indent:-7874pt`, `<p style="text-indent:-7874pt">x</p>`},
		{"start number", `<a:pPr><a:buAutoNum type="arabicPeriod" startAt="0"/></a:pPr>`, ``, `startAt="0"`,
			`data-start="0"`, `<ol><li data-type="arabicPeriod" data-start="0">x</li></ol>`},
		{"font size", ``, ` sz="50"`, `sz="50"`,
			`font-size:0.5pt`, `<p><span style="font-size:0.5pt">x</span></p>`},
		{"letter spacing", ``, ` spc="-500000"`, `spc="-500000"`,
			`letter-spacing:-5000pt`, `<p><span style="letter-spacing:-5000pt">x</span></p>`},
	} {
		t.Run(c.name, func(t *testing.T) {
			bad := `<a:p>` + c.pPr + `<a:r><a:rPr lang="en-US" b="1"` + c.rPr + `/>`
			path := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": bytes.Replace(src, []byte(anchor), []byte(bad), 1)})
			h := shownHTML(t, path, "s2")
			if !strings.Contains(h, c.shown) || !strings.Contains(h, ">API<") {
				t.Fatalf("read shows %s, want %s in it", h, c.shown)
			}
			// Identity: read's html sent back is accepted and writes nothing.
			res, err := Run(path, textSet("slide1/s2", h), Options{DryRun: true})
			if err != nil {
				t.Fatalf("identity text.set refused: %v\n%s", err, h)
			}
			if len(res.Parts) != 0 {
				t.Errorf("identity text.set changed %v", res.Parts)
			}
			// An edit elsewhere in the paragraph keeps the stored value.
			out := filepath.Join(t.TempDir(), "out.pptx")
			if _, err := Run(path, textSet("slide1/s2", strings.Replace(h, ">API<", ">APIs<", 1)), Options{Out: out}); err != nil {
				t.Fatalf("edit beside the value refused: %v", err)
			}
			if got := slideBytes(t, out); !bytes.Contains(got, []byte(c.stored)) || !bytes.Contains(got, []byte(">APIs<")) {
				t.Errorf("the edit lost %s or did not write:\n%s", c.stored, got)
			}
			// Where the text does not hold it, the value is refused.
			_, err = Run(path, textSet("slide1/s3", c.fresh), Options{DryRun: true})
			if e := oneError(err); e == nil || e.Code != cli.CodeInvalidOperation || e.Path != "ops[0].html" {
				t.Errorf("new value %s: err = %v, want invalid_operation at ops[0].html", c.fresh, err)
			}
		})
	}
}

// oneError returns the one contract error err is, whether found with
// the plan (a list of one) or by an operation; nil for any other.
func oneError(err error) *cli.Error {
	var es cli.Errors
	var e *cli.Error
	switch {
	case errors.As(err, &es):
		if len(es) == 1 {
			return es[0]
		}
	case errors.As(err, &e):
		return e
	}
	return nil
}

// textSet returns a plan of one text.set of html at the address at.
func textSet(at, html string) []byte {
	return []byte(`{"ops":[{"op":"text.set","at":` + strconv.Quote(at) + `,"html":` + strconv.Quote(html) + `}]}`)
}

// shownHTML returns the html read shows for object id of slide1.
func shownHTML(t *testing.T, path, id string) string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		t.Fatal(err)
	}
	s, err := d.ReadSlide("/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	for _, o := range s.Objects {
		if o.ID == id && o.Text != nil {
			return o.Text.HTML
		}
	}
	t.Fatalf("no text object %s", id)
	return ""
}

// slideBytes returns the bytes of slide1 of the deck at path.
func slideBytes(t *testing.T, path string) []byte {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	pt, err := p.Part("/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	b, err := pt.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return b
}
