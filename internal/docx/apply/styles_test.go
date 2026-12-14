package apply

import (
	"bytes"
	"fmt"
	"math/rand/v2"
	"os"
	"strings"
	"testing"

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
		specs = append(specs, &ops.FormatParagraph{At: ops.ParagraphAddress(at), Style: &id})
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
	op := &ops.FormatParagraph{At: "0000000C", Style: new("Callout")}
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

// TestStyleLaws creates two named styles on private copies and checks
// repeated assignments with the paragraph target and fault laws.
func TestStyleLaws(t *testing.T) {
	fixture := writeDocx(t, `<w:p w14:paraId="0000000A"/>`)
	rep := reportInputs(t, append([]string{fixture}, lawInputs(t)...), func(t *testing.T, in string, _ int, rep *laws.Report) {
		ids := bodyParagraphIDs(t, in)
		if len(ids) == 0 {
			return
		}
		path := laws.Private(t, in)
		insert := &ops.InsertParagraph{At: ops.InsertAnchor(ids[0]), Position: "before", HTML: ops.ParagraphContent{List: true, Items: []string{`<p data-style="LawBlue">One</p>`, `<p data-style="LawBlue">Two</p>`}}}
		p, d := ops.ParsePlanJSON(planOf(t, path, "direct", insert))
		if d != nil {
			t.Fatal(d)
		}
		p.Styles = []ops.StyleDefinition{{ID: "LawBlue", CSS: "color:#0000FF"}, {ID: "LawRed", CSS: "color:#FF0000"}}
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
		s := textReplaceSuite(laws.Direct)
		s.Name = "paragraph.format named styles"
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
					values = append(values, laws.Value[string]{Target: laws.Target{Part: doc.Pkg.DocumentPartName(), Addr: doc.ParaIDs().IDs[para.Node].ID}, V: id})
				}
			}
			if len(values) != 2 {
				t.Fatalf("expected two styled paragraphs, got %v", values)
			}
			return values, nil
		}
		s.Vary = func(_ *rand.Rand, _ laws.Target, v string) string {
			if v == "LawBlue" {
				return "LawRed"
			}
			return "LawBlue"
		}
		s.Set = func(target laws.Target, v string) laws.Op {
			return &ops.FormatParagraph{At: ops.ParagraphAddress(target.Addr), Style: &v}
		}
		s.Fail = func() laws.Op {
			return &ops.FormatParagraph{At: ops.ParagraphAddress(ids[0]), Style: new("MissingLawStyle")}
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
