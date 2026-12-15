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

// TestOutOfGrammarValueSentBack extends TestOutOfRangeValueSentBack to
// every other value read shows that the text grammar's checks refuse:
// enumerations and strings outside their schema type (an alignment, an
// underline, a strike, an autonumber scheme, a level past 9, a language
// tag with a space), colours the schema does not allow (an unknown
// scheme or preset colour, a hex of three digits) and tab stops and
// sizes outside the grammar's form. Each is a defect of the input
// (docs/contract.md section 10) that read shows as stored: sent back
// it writes nothing, an edit beside it keeps it, and where the text
// does not hold it, it is refused, invalid_operation at ops[0].html.
// A theme font reference no CSS variable can name is shown quoted.
func TestOutOfGrammarValueSentBack(t *testing.T) {
	src := slideSource(t)
	const anchor = `<a:p><a:r><a:rPr lang="en-US" b="1"/>`
	if !bytes.Contains(src, []byte(anchor)) {
		t.Fatalf("the fixture lacks %s", anchor)
	}
	for _, c := range []struct {
		name, pPr, rAttrs, rKids, stored, shown, fresh string
	}{
		{"alignment", `<a:pPr algn="middle"/>`, ``, ``, `algn="middle"`,
			`data-algn="middle"`, `<p data-algn="middle">x</p>`},
		{"level", `<a:pPr lvl="11"/>`, ``, ``, `lvl="11"`,
			`data-level="12"`, `<p data-level="12">x</p>`},
		{"autonumber scheme", `<a:pPr><a:buAutoNum type="romanFoo"/></a:pPr>`, ``, ``, `type="romanFoo"`,
			`data-type="romanFoo"`, `<ol><li data-type="romanFoo">x</li></ol>`},
		{"start number not a number", `<a:pPr><a:buAutoNum type="arabicPeriod" startAt="one"/></a:pPr>`, ``, ``, `startAt="one"`,
			`data-start="one"`, `<ol><li data-type="arabicPeriod" data-start="one">x</li></ol>`},
		{"empty bullet character", `<a:pPr><a:buChar char=""/></a:pPr>`, ``, ``, `char=""`,
			`data-char=""`, `<ul><li data-char="">x</li></ul>`},
		{"bullet scheme colour", `<a:pPr><a:buClr><a:schemeClr val="accent9"/></a:buClr></a:pPr>`, ``, ``, `val="accent9"`,
			`data-bu-color="accent9`, `<p data-bu-color="accent9">x</p>`},
		{"negative tab stop", `<a:pPr><a:tabLst><a:tab pos="-12700"/></a:tabLst></a:pPr>`, ``, ``, `pos="-12700"`,
			`data-tabs="-1pt"`, `<p data-tabs="-1pt">x</p>`},
		{"tab alignment", `<a:pPr><a:tabLst><a:tab pos="12700" algn="mid"/></a:tabLst></a:pPr>`, ``, ``, `algn="mid"`,
			`data-tabs="1pt:mid"`, `<p data-tabs="1pt:mid">x</p>`},
		{"underline", ``, ` u="wavyTriple"`, ``, `u="wavyTriple"`,
			`data-u="wavyTriple"`, `<p><u data-u="wavyTriple">x</u></p>`},
		{"strike", ``, ` strike="triple"`, ``, `strike="triple"`,
			`data-strike="triple"`, `<p><s data-strike="triple">x</s></p>`},
		{"negative font size", ``, ` sz="-100"`, ``, `sz="-100"`,
			`font-size:-1pt`, `<p><span style="font-size:-1pt">x</span></p>`},
		{"language with a space", ``, ` lang="en US"`, ``, `lang="en US"`,
			`lang="en US"`, `<p lang="en US">x</p>`},
		{"scheme colour", ``, ``, `<a:solidFill><a:schemeClr val="accent9"/></a:solidFill>`, `val="accent9"`,
			`color:var(--accent9)`, `<p><span style="color:var(--accent9)">x</span></p>`},
		{"preset colour", ``, ``, `<a:solidFill><a:prstClr val="ultraViolet"/></a:solidFill>`, `val="ultraViolet"`,
			`data-color="prst:ultraViolet`, `<p><span data-color="prst:ultraViolet">x</span></p>`},
		{"short hex", ``, ``, `<a:solidFill><a:srgbClr val="F00"/></a:solidFill>`, `val="F00"`,
			`data-color="#F00"`, `<p><span data-color="#F00">x</span></p>`},
		{"highlight system colour", ``, ``, `<a:highlight><a:sysClr val="neonGlow"/></a:highlight>`, `val="neonGlow"`,
			`data-highlight="sys:neonGlow`, `<p><span data-highlight="sys:neonGlow">x</span></p>`},
		// Not a schema fault: a typeface is any string. read quotes a
		// + name no CSS variable can hold, which reads back as stored
		// and is taken new too (fresh "").
		{"theme font reference", ``, ``, `<a:latin typeface="+mj lt"/>`, `typeface="+mj lt"`,
			`font-family:'+mj lt'`, ``},
	} {
		t.Run(c.name, func(t *testing.T) {
			rpr := `<a:rPr lang="en-US" b="1"` + c.rAttrs + `/>`
			if c.rKids != "" {
				rpr = `<a:rPr lang="en-US" b="1"` + c.rAttrs + `>` + c.rKids + `</a:rPr>`
			}
			if c.name == "language with a space" {
				rpr = `<a:rPr b="1"` + c.rAttrs + `/>`
			}
			bad := `<a:p>` + c.pPr + `<a:r>` + rpr
			path := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": bytes.Replace(src, []byte(anchor), []byte(bad), 1)})
			h := shownHTML(t, path, "s2")
			if !strings.Contains(h, c.shown) || !strings.Contains(h, ">API<") {
				t.Fatalf("read shows %s, want %s in it", h, c.shown)
			}
			res, err := Run(path, textSet("slide1/s2", h), Options{DryRun: true})
			if err != nil {
				t.Fatalf("identity text.set refused: %v\n%s", err, h)
			}
			if len(res.Parts) != 0 {
				t.Errorf("identity text.set changed %v", res.Parts)
			}
			out := filepath.Join(t.TempDir(), "out.pptx")
			if _, err := Run(path, textSet("slide1/s2", strings.Replace(h, ">API<", ">APIs<", 1)), Options{Out: out}); err != nil {
				t.Fatalf("edit beside the value refused: %v", err)
			}
			if got := slideBytes(t, out); !bytes.Contains(got, []byte(c.stored)) || !bytes.Contains(got, []byte(">APIs<")) {
				t.Errorf("the edit lost %s or did not write:\n%s", c.stored, got)
			}
			if c.fresh == "" {
				return
			}
			_, err = Run(path, textSet("slide1/s3", c.fresh), Options{DryRun: true})
			if e := oneError(err); e == nil || e.Code != cli.CodeInvalidOperation || e.Path != "ops[0].html" {
				t.Errorf("new value %s: err = %v, want invalid_operation at ops[0].html", c.fresh, err)
			}
		})
	}
}

// TestOutOfSchemaFieldSentBack holds the same rule for object.set: a
// field value read --detail full shows that the plan's schema checks
// refuse (a preset geometry, colour, dash, line cap or arrow the schema
// does not list, a hex colour of three digits, a text body anchor,
// vertical type or column count outside its type, a glue site below 0)
// is a defect of the input the object stores. read's fields sent back
// write nothing; changing another field of the object keeps the value
// byte for byte; and where the object does not hold it, the value is
// refused, invalid_operation at that field. Fills read shows as XML
// (--detail full adds xml) go back unchanged the same way. Visio-free
// and Office-free: no Office app opens these outputs (the bytes kept
// are the input's own).
func TestOutOfSchemaFieldSentBack(t *testing.T) {
	src := slideSource(t)
	const shape = `<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent1"/></a:solidFill>`
	const conn = `<a:ln w="12700"><a:tailEnd type="triangle"/></a:ln>`
	const body = `<a:bodyPr anchor="ctr"/>`
	for _, c := range []struct {
		name, old, new, id, stored, shown, fresh, field string
	}{
		{"geometry preset", shape, `<a:prstGeom prst="fooShape"><a:avLst/></a:prstGeom>`, "s2", `prst="fooShape"`,
			`"geom":"fooShape"`, `{"op":"object.set","at":"slide1/s3","geom":"fooShape"}`, "geom"},
		{"scheme colour", shape, `<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent9"/></a:solidFill>`, "s2", `val="accent9"`,
			`"fill":{"scheme":"accent9"}`, `{"op":"object.set","at":"slide1/s3","fill":{"scheme":"accent9"}}`, "fill"},
		{"short hex and modifier", shape, `<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="F00"><a:alpha val="-5"/></a:srgbClr></a:solidFill>`, "s2", `<a:srgbClr val="F00"><a:alpha val="-5"/>`,
			`"fill":{"rgb":"F00","mods":[{"alpha":-5}]}`, `{"op":"object.set","at":"slide1/s3","fill":{"rgb":"F00"}}`, "fill"},
		{"gradient fill as XML", shape, `<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs></a:gsLst></a:gradFill>`, "s2", `<a:gs pos="100000">`,
			// A fill shown as XML is read-only: elsewhere it is refused
			// as one (operation_failed), not as a schema fault.
			`"fill":{"type":"gradFill","xml":`, `{"op":"object.set","at":"slide1/s3","fill":{"type":"gradFill","xml":"<a:gradFill/>"}}`, ""},
		{"dash, cap and arrow", conn, `<a:ln w="12700" cap="weird"><a:prstDash val="zigzag"/><a:headEnd type="harpoon" w="huge"/><a:tailEnd type="triangle"/></a:ln>`, "s4", `<a:ln w="12700" cap="weird"><a:prstDash val="zigzag"/><a:headEnd type="harpoon" w="huge"/>`,
			`"dash":"zigzag","cap":"weird","head":"harpoon w=huge"`, `{"op":"object.set","at":"slide1/s3","line":{"w":1,"dash":"zigzag"}}`, "line"},
		{"text body", body, `<a:bodyPr anchor="middle" vert="sideways" numCol="0"/>`, "s2", `<a:bodyPr anchor="middle" vert="sideways" numCol="0"/>`,
			`"anchor":"middle"`, `{"op":"object.set","at":"slide1/s3","text":{"anchor":"middle"}}`, "text"},
		{"glue site", `<a:stCxn id="2" idx="3"/>`, `<a:stCxn id="2" idx="-1"/>`, "s4", `idx="-1"`,
			`"from_glue":"s2:-1"`, `{"op":"object.set","at":"slide1/s4","from_glue":"s3:-1"}`, "from_glue"},
	} {
		t.Run(c.name, func(t *testing.T) {
			if !bytes.Contains(src, []byte(c.old)) {
				t.Fatalf("the fixture lacks %s", c.old)
			}
			path := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": bytes.Replace(src, []byte(c.old), []byte(c.new), 1)})
			op := shownFields(t, path, "slide1/"+c.id)
			if !strings.Contains(op, c.shown) {
				t.Fatalf("read shows %s, want %s in it", op, c.shown)
			}
			// Identity: read's fields sent back are accepted and write nothing.
			res, err := Run(path, planOf(op), Options{DryRun: true})
			if err != nil {
				t.Fatalf("identity object.set refused: %v\n%s", err, op)
			}
			if len(res.Parts) != 0 {
				t.Errorf("identity object.set changed %v", res.Parts)
			}
			// Another field changed beside it keeps the stored value.
			out := filepath.Join(t.TempDir(), "out.pptx")
			renamed := strings.Replace(op, `"op":"object.set"`, `"op":"object.set","descr":"renamed"`, 1)
			if _, err := Run(path, planOf(renamed), Options{Out: out}); err != nil {
				t.Fatalf("edit beside the value refused: %v", err)
			}
			if got := slideBytes(t, out); !bytes.Contains(got, []byte(c.stored)) || !bytes.Contains(got, []byte(`descr="renamed"`)) {
				t.Errorf("the edit lost %s or did not write:\n%s", c.stored, got)
			}
			// Where the object does not hold it, the value is refused.
			code, at := cli.CodeInvalidOperation, "ops[0]."+c.field
			if c.field == "" {
				// A fill shown as XML: another fill's xml is not the
				// object's, refused at the fill (hunt5 #5).
				code, at = cli.CodeOperationFailed, "ops[0].fill"
			}
			_, err = Run(path, planOf(c.fresh), Options{DryRun: true})
			if e := oneError(err); e == nil || e.Code != code || e.Path != at {
				t.Errorf("new value %s: err = %v, want %s at %s", c.fresh, err, code, at)
			}
		})
	}
	// A fill shown as XML sent back with another fill's xml is refused:
	// the xml must be the fill the object holds.
	grad := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": bytes.Replace(src, []byte(shape),
		[]byte(`<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs></a:gsLst></a:gradFill>`), 1)})
	if _, err := Run(grad, planOf(`{"op":"object.set","at":"slide1/s2","fill":{"type":"gradFill","xml":"<a:gradFill/>"}}`), Options{DryRun: true}); err == nil {
		t.Error("a gradFill sent back with another fill's xml was taken")
	}
	// A connector's box beside its from and to, as read shows it, is
	// taken unchanged; a box that moves it is still refused.
	path := testdeck.MinimalWith(t, nil)
	op := shownFields(t, path, "slide1/s4")
	moved := strings.Replace(op, `"box":[252,`, `"box":[250,`, 1)
	if moved == op {
		t.Fatalf("no box to move in %s", op)
	}
	if _, err := Run(path, planOf(moved), Options{DryRun: true}); err == nil || !strings.Contains(err.Error(), "not both") {
		t.Errorf("a moved box beside from and to: err = %v, want the box refused", err)
	}
}

// shownFields returns object.set of object id of slide1 with every
// field read --detail full shows for it (sendBackOps).
func shownFields(t *testing.T, path, id string) string {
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
	ops, labels, err := sendBackOps(t, d, "/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	for i, l := range labels {
		if l == id+" fields" {
			return ops[i]
		}
	}
	t.Fatalf("read shows no fields for %s", id)
	return ""
}
