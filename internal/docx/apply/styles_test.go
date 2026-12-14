package apply

import (
	"bytes"
	"fmt"
	"math/rand/v2"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// stylePlan defines a style and assigns it to the supplied paragraphs.
func stylePlan(t testing.TB, path, id string, ats ...string) []byte {
	t.Helper()
	var specs []ops.Spec
	for _, at := range ats {
		specs = append(specs, &ops.FormatParagraph{At: ops.OneParagraph(ops.ParagraphAddress(at)), Style: &id})
	}
	p, d := ops.ParsePlanJSON(planOf(t, path, "direct", specs...))
	if d != nil {
		t.Fatal(d)
	}
	p.Styles = []ops.StyleDefinition{{ID: id, CSS: "font-weight:bold;color:#123456;margin-bottom:6pt;text-align:center;"}}
	return []byte(p.CanonicalJSON())
}

// TestStyleReuse checks creation, direct overrides, persistence, identity and collisions.
func TestStyleReuse(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>A</w:t></w:r></w:p><w:p w14:paraId="0000000B"/><w:p w14:paraId="0000000C"/>`)
	c := commit(t, path, stylePlan(t, path, "Callout", "0000000A", "0000000B"))
	if c.Outcome != Committed {
		t.Fatal(c.Diagnostic)
	}
	r, err := read.Read(c.Snapshot, "document", "", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	markup := r.Value["markup"].(string)
	css, _ := r.Value["styles"].(read.Object)["Callout"].(string)
	if strings.Count(markup, `data-style="Callout"`) != 2 || !strings.Contains(markup, "text-align:right") || !strings.Contains(css, "color:#123456") || !strings.Contains(css, "margin-bottom:6pt") || !strings.Contains(css, "font-weight:bold") {
		t.Fatalf("%s %s", markup, css)
	}
	op := &ops.FormatParagraph{At: ops.OneParagraph("0000000C"), Style: new("Callout")}
	if got := commit(t, path, planOf(t, path, "direct", op)); len(got.Changed) != 1 {
		t.Fatalf("%+v", got.Diagnostic)
	}
	if got := commit(t, path, planOf(t, path, "direct", op)); len(got.Parts) != 0 {
		t.Fatal(got.Parts)
	}
	before, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct{ id, at, field string }{{"callout", "0000000C", "styles[0].id"}, {"Another", "0000000F", "ops[0].at"}} {
		p, d := ops.ParsePlanJSON(stylePlan(t, path, tc.id, tc.at))
		if d != nil {
			t.Fatal(d)
		}
		got, err := Run(path, p, Options{Commit: p.PreviewKey()})
		if err != nil || got.Outcome != Rejected || got.Diagnostic.Path != tc.field {
			t.Fatalf("%v %+v", err, got.Diagnostic)
		}
		after, err := os.ReadFile(path)
		if err != nil || !bytes.Equal(before, after) {
			t.Fatalf("rejection changed file: %v", err)
		}
	}
}

// TestStyleReferenceCollision prevents a new definition from silently
// changing an untargeted paragraph with an unresolved style reference.
func TestStyleReferenceCollision(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"/><w:p w14:paraId="0000000B"><w:pPr><w:pStyle w:val="Reserved"/></w:pPr></w:p>`)
	got, err := runText(path, stylePlan(t, path, "Reserved", "0000000A"), Options{})
	if err != nil {
		t.Fatal(err)
	}
	if got.Outcome != Rejected || got.Diagnostic.Path != "styles[0].id" {
		t.Fatalf("%+v", got.Diagnostic)
	}
}

// TestStyleLaws checks named paragraph and character styles on private
// copies with the identity, sequencing and fault laws.
func TestStyleLaws(t *testing.T) {
	fixture := writeDocx(t, `<w:p w14:paraId="0000000A"/>`)
	rep := reportInputs(t, append([]string{fixture}, lawInputs(t)...), func(t *testing.T, in string, _ int, rep *laws.Report) {
		ids := bodyParagraphIDs(t, in)
		if len(ids) == 0 {
			return
		}
		path := laws.Private(t, in)
		insert := &ops.InsertParagraph{At: ops.InsertAnchor(ids[0]), Position: "before", HTML: ops.ParagraphContent{List: true, Items: []string{`<p data-style="LawBlue"><span data-style="LawKey">One</span></p>`, `<p data-style="LawBlue"><span data-style="LawKey">Two</span></p>`}}}
		p, d := ops.ParsePlanJSON(planOf(t, path, "direct", insert))
		if d != nil {
			t.Fatal(d)
		}
		p.Styles = []ops.StyleDefinition{
			{ID: "LawBlue", CSS: "color:#0000FF"}, {ID: "LawRed", BasedOn: new("LawBlue"), CSS: "color:#FF0000"},
			{ID: "LawKey", Type: new("character"), CSS: "font-style:italic"}, {ID: "LawStrong", Type: new("character"), BasedOn: new("LawKey"), CSS: "font-weight:bold"},
		}
		got, err := Run(path, p, Options{Commit: p.PreviewKey(), View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if got.Outcome != Committed {
			if got.Diagnostic.Code == "unreadable_target" && in != fixture {
				t.Log(got.Diagnostic)
				return
			}
			t.Fatalf("style setup: %+v", got.Diagnostic)
		}
		for _, character := range []bool{false, true} {
			s := textReplaceSuite(laws.Direct)
			s.Name = "paragraph.format named styles"
			first, second := "LawBlue", "LawRed"
			if character {
				s.Name = "text.format named styles"
				s.Owns = textFormatSuite().Owns
				first, second = "LawKey", "LawStrong"
			}
			s.Read = func(path string) ([]laws.Value[string], error) {
				b, err := os.ReadFile(path) //nolint:gosec // G304: the law's private copy
				if err != nil {
					return nil, err
				}
				doc, err := model.OpenDocument(b)
				if err != nil {
					return nil, err
				}
				var values []laws.Value[string]
				for _, para := range doc.XML.Paragraphs() {
					if id, ok := model.ParagraphStyle(para.Node); ok && (id == "LawBlue" || id == "LawRed") {
						addr := doc.ParaIDs().IDs[para.Node].ID
						if character {
							seg := model.BuildSegments(para.Node)
							if len(seg) != 1 || seg[0].Run == nil {
								return nil, fmt.Errorf("expected one styled run in %s", addr)
							}
							id = build.DirectFormat(model.ChildW(seg[0].Run, "rPr")).CharacterStyle.V
							addr += "|" + seg[0].Text
						}
						values = append(values, laws.Value[string]{Target: laws.Target{Part: doc.Pkg.DocumentPartName(), Addr: addr}, V: id})
					}
				}
				if len(values) != 2 {
					t.Fatalf("expected two styled paragraphs, got %v", values)
				}
				return values, nil
			}
			s.Vary = func(_ *rand.Rand, _ laws.Target, v string) string {
				if v == first {
					return second
				}
				return first
			}
			s.Set = func(target laws.Target, v string) laws.Op {
				if character {
					at, text, _ := strings.Cut(target.Addr, "|")
					return &ops.FormatText{At: ops.ParagraphAddress(at), Select: text, Style: &v}
				}
				return &ops.FormatParagraph{At: ops.ParagraphTargets{List: true, Items: []ops.ParagraphAddress{ops.ParagraphAddress(target.Addr)}}, Style: &v}
			}
			s.Fail = func() laws.Op {
				if character {
					return &ops.FormatText{At: ops.ParagraphAddress(ids[0]), Select: "x", Style: new("MissingLawStyle")}
				}
				return &ops.FormatParagraph{At: ops.OneParagraph(ops.ParagraphAddress(ids[0])), Style: new("MissingLawStyle")}
			}
			s.Apply = func(src, dst string, list []laws.Op) error {
				specs := make([]ops.Spec, len(list))
				for i, o := range list {
					specs[i] = o.(ops.Spec)
				}
				plan, d := ops.ParsePlanJSON(planOf(t, src, "direct", specs...))
				if d != nil {
					return d
				}
				r, err := Run(src, plan, Options{Commit: plan.PreviewKey(), Out: dst, View: viewOpt})
				if err != nil {
					return err
				}
				if r.Outcome == Rejected {
					return refusal{r.Diagnostic}
				}
				return sameHazards(r)
			}
			s.Check(t, path, 4, rep)
		}
	})
	t.Log(rep)
}

// TestScalingStyles checks style creation as the body grows.
func TestScalingStyles(t *testing.T) {
	laws.Scales(t, "docx define style", func(n int) (func() error, error) {
		path := writeDocx(t, largeBody(n))
		p, d := ops.ParsePlanJSON(stylePlan(t, path, "Callout", "00000001"))
		if d != nil {
			return nil, d
		}
		return func() error {
			r, err := Run(path, p, Options{View: viewOpt})
			if err != nil {
				return err
			}
			if r.Outcome != Previewed {
				return fmt.Errorf("style preview: %+v", r.Diagnostic)
			}
			return nil
		}, nil
	})
}

// TestStyleRoundTrip distinguishes inheritance from direct properties that
// currently agree with the style and those that explicitly turn it off.
func TestStyleRoundTrip(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>First</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>Second</w:t></w:r><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t>Third</w:t></w:r></w:p>`)
	c := commit(t, path, stylePlan(t, path, "Callout", "0000000A"))
	r, err := read.Read(c.Snapshot, "document", "", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	markup := r.Value["markup"].(string)
	want := `<p id="0000000A" data-style="Callout">First<b>Second</b><span style="font-weight:normal;">Third</span></p>`
	if !strings.Contains(markup, want) {
		t.Fatal(markup)
	}
	commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000000A", HTML: want}))
	if xml := mainXML(t, path); strings.Count(xml, "<w:b/") != 1 || strings.Count(xml, `<w:b w:val="0"`) != 1 || strings.Contains(xml, `<w:b/></w:rPr><w:t>First`) {
		t.Fatal(xml)
	}
}

// TestCharacterStyles checks derived styles, HTML round trips and tracked removal.
func TestCharacterStyles(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>Key rest</w:t></w:r></w:p>`)
	op := &ops.FormatText{At: "0000000A", Select: "Key", Style: new("StrongKey")}
	plan, d := ops.ParsePlanJSON(planOf(t, path, "direct", op))
	if d != nil {
		t.Fatal(d)
	}
	plan.Styles = []ops.StyleDefinition{
		{ID: "Key", Type: new("character"), CSS: "color:#224488"},
		{ID: "StrongKey", Type: new("character"), BasedOn: new("Key"), CSS: "font-weight:bold"},
	}
	c := commit(t, path, []byte(plan.CanonicalJSON()))
	r, err := read.Read(c.Snapshot, "document", "", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	want := `<p id="0000000A"><span data-style="StrongKey">Key</span> rest</p>`
	if !strings.Contains(r.Value["markup"].(string), want) || r.Value["styles"].(read.Object)["StrongKey"] != "color:#224488;font-weight:bold;" {
		t.Fatal(r.Value)
	}
	styles, err := read.Read(c.Snapshot, "styles", "", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	info := styles.Value["styles"].([]any)[1].(read.Object)
	if info["based_on"] != "Key" || info["css"] != "color:#224488;font-weight:bold;" {
		t.Fatal(info)
	}
	if got := commit(t, path, planOf(t, path, "direct", op)); len(got.Parts) != 0 {
		t.Fatal(got.Parts)
	}
	commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000000A", HTML: want}))
	if xml := mainXML(t, path); !strings.Contains(xml, `w:rStyle w:val="StrongKey"`) || strings.Contains(xml, "w:color") {
		t.Fatal(xml)
	}
	commit(t, path, planOf(t, path, "track", &ops.FormatText{At: "0000000A", Select: "Key", Clear: []string{"style"}}))
	if xml := mainXML(t, path); !strings.Contains(xml, "w:rPrChange") || strings.Count(xml, "w:rStyle") != 1 {
		t.Fatal(xml)
	}
}

// TestParagraphTargets checks group expansion, deduplication and rollback.
func TestParagraphTargets(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"/>`)
	insert := &ops.InsertParagraph{At: "0000000A", Position: "after", Alias: new("g"), HTML: ops.ParagraphContent{List: true, Items: []string{"First", "Second"}}}
	op := &ops.FormatParagraph{At: ops.ParagraphTargets{List: true, Items: []ops.ParagraphAddress{"$g", "$g_1", "0000000B"}}, Alignment: new("center")}
	before := mainXML(t, path)
	got, err := runText(path, planOf(t, path, "direct", insert, op), Options{})
	if err != nil || got.Outcome != Rejected || got.Diagnostic.Path != "ops[1].at[2]" || before != mainXML(t, path) {
		t.Fatalf("%v %+v", err, got)
	}
	op.At.Items[2] = "0000000A"
	commit(t, path, planOf(t, path, "direct", insert, op))
	if xml := mainXML(t, path); strings.Count(xml, `w:val="center"`) != 3 {
		t.Fatal(xml)
	}
	op.At.Items = []ops.ParagraphAddress{"0000000A", "0000000A"}
	op.Alignment = new("right")
	commit(t, path, planOf(t, path, "track", op))
	if xml := mainXML(t, path); strings.Count(xml, "<w:pPrChange") != 1 {
		t.Fatal(xml)
	}
}

// TestInvalidStyleBases refuses cycles, unknown parents and type mismatches
// before any definition or assignment can be persisted.
func TestInvalidStyleBases(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"/>`)
	before, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	for _, base := range []string{"Missing", "Self", "Key"} {
		p, d := ops.ParsePlanJSON(stylePlan(t, path, "Self", "0000000A"))
		if d != nil {
			t.Fatal(d)
		}
		p.Styles[0].BasedOn = &base
		p.Styles = append([]ops.StyleDefinition{{ID: "Key", Type: new("character"), CSS: "color:#123456"}}, p.Styles...)
		got, err := Run(path, p, Options{Commit: p.PreviewKey()})
		if err != nil || got.Outcome != Rejected || got.Diagnostic.Path != "styles[1].based_on" {
			t.Fatalf("%s: %v %+v", base, err, got)
		}
		after, err := os.ReadFile(path)
		if err != nil || !bytes.Equal(before, after) {
			t.Fatalf("bad base changed file: %v", err)
		}
	}
}

// TestSharedStyleOverride checks that hoisting shared direct CSS never
// erases its provenance when the named style has the same value.
func TestSharedStyleOverride(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:rPr><w:color w:val="123456"/><w:sz w:val="26"/></w:rPr><w:t>A</w:t></w:r></w:p>`)
	c := commit(t, path, stylePlan(t, path, "Callout", "0000000A"))
	r, err := read.Read(c.Snapshot, "document", "", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	want := `<p id="0000000A" data-style="Callout" style="font-size:13pt;"><span style="color:#123456;">A</span></p>`
	if !strings.Contains(r.Value["markup"].(string), want) {
		t.Fatal(r.Value)
	}
	commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000000A", HTML: want}))
	if xml := mainXML(t, path); !strings.Contains(xml, `w:color w:val="123456"`) || !strings.Contains(xml, `w:sz w:val="26"`) || strings.Contains(xml, "<w:b/") {
		t.Fatal(xml)
	}
}
