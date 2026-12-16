package main

import (
	"fmt"
	"reflect"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// task uses independently authored before and desired final HTML.
type task struct{ name, prompt, before, after string }

// tasks covers targeting, style provenance, table structure and review metadata.
func tasks() []task {
	return []task{
		{"occurrence", "In South only, replace the second red with blue.",
			"<p>North red red</p><p>South red red</p>", "<p>North red red</p><p>South red blue</p>"},
		{"format", "Replace June with July. Keep the Quote style and all direct formatting.",
			`<p class="Quote">Due <b>June</b> now</p>`, `<p class="Quote">Due <b>July</b> now</p>`},
		{"styles", "Apply the existing Quote paragraph style to both notes. Keep direct formatting.",
			"<p>Note A</p><p>Body</p><p>Note <b>B</b></p>", `<p class="Quote">Note A</p><p>Body</p><p class="Quote">Note <b>B</b></p>`},
		{"table", "Change 15 to 17 only under Q2. Preserve the merged heading.",
			`<table><tr><td colspan="2">Sales</td></tr><tr><td>Q1</td><td>Q2</td></tr><tr><td>15</td><td>15</td></tr></table>`,
			`<table><tr><td colspan="2">Sales</td></tr><tr><td>Q1</td><td>Q2</td></tr><tr><td>15</td><td>17</td></tr></table>`},
		{"override", "Change May to June, keeping explicit italic on the word even though Quote is italic.", `<p class="Quote"><i>May</i></p>`, `<p class="Quote"><i>June</i></p>`},
		{"sections", "Replace draft with final in the second section only.", `<p>draft</p><section/><p>draft</p>`, `<p>draft</p><section/><p>final</p>`},
		{"overlap", "Replace pending with ready in the paragraph immediately after both overlapping comments end.", `<p>Alpha</p><p>Beta</p><p>pending</p><p>pending</p>`, `<p>Alpha</p><p>Beta</p><p>ready</p><p>pending</p>`},
		{"review", "As Ann, track replacing draft with final and add one comment 'Check' on the first paragraph's budget.",
			"<p>draft budget</p><p>budget</p>", "<p>final budget</p><p>budget</p>"},
	}
}

// reference builds known-good plans for testing both executables without a model.
func (t task) reference(input []byte, bulk bool) (string, error) {
	d, err := model.OpenDocument(input)
	if err != nil {
		return "", err
	}
	ps := d.XML.Paragraphs()
	addr := func(i int) ops.ParagraphAddress { return ops.ParagraphAddress(d.ParaIDs().IDs[ps[i].Node].ID) }
	mode := ops.ChangeMode(ops.ModeDirect)
	var specs []ops.Spec
	switch t.name {
	case "occurrence":
		specs = append(specs, &ops.ReplaceText{At: addr(1), Select: "red", Occurrence: new(ops.Whole(2)), With: "blue"})
	case "format":
		specs = append(specs, &ops.ReplaceText{At: addr(0), Select: "June", With: "July"})
	case "styles":
		ids := []ops.ParagraphAddress{addr(0), addr(2)}
		if bulk {
			specs = append(specs, &ops.FormatParagraph{At: ops.ParagraphTargets{List: true, Items: ids}, Style: new("Quote")})
		} else {
			for _, id := range ids {
				specs = append(specs, &ops.FormatParagraph{At: ops.OneParagraph(id), Style: new("Quote")})
			}
		}
	case "table":
		specs = append(specs, &ops.ReplaceText{At: addr(4), Select: "15", With: "17"})
	case "override":
		specs = append(specs, &ops.ReplaceText{At: addr(0), Select: "May", With: "June"})
	case "sections":
		specs = append(specs, &ops.ReplaceText{At: addr(1), Select: "draft", With: "final"})
	case "overlap":
		specs = append(specs, &ops.ReplaceText{At: addr(2), Select: "pending", With: "ready"})
	case "review":
		mode = ops.ModeTrack
		specs = append(specs, &ops.ReplaceText{At: addr(0), Select: "draft", With: "final"}, &ops.CommentAdd{At: addr(0), Select: new("budget"), Text: "Check"})
	}
	plan, diag := ops.NewPlan(ops.SourceHash(d.SourceString()), "Ann", mode, specs...)
	if diag != nil {
		return "", diag
	}
	return string(plan.CanonicalJSON()), nil
}

// grade separates target mistakes, formatting regressions and review failures.
type grade struct {
	WrongTarget bool `json:"wrong_target"`
	Formatting  bool `json:"unintended_formatting"`
	Review      bool `json:"review_error"`
}

// formats returns the direct formatting on each visible character, independent
// of run splitting. A named style and its flattened equivalent are different.
func formats(p model.Paragraph) []html.Fmt {
	var out []html.Fmt
	for _, s := range model.BuildSegments(p.Node) {
		if s.Wrap == model.WrapDel || s.Run == nil {
			continue
		}
		f := build.DirectFormat(model.ChildW(s.Run, "rPr"))
		for range s.Text {
			out = append(out, f)
		}
	}
	return out
}

// check compares the actual Word document to the authored target, including
// original-view text, paragraph styles, table spans and comment anchors.
func (t task) check(output []byte) (grade, error) {
	expected, err := create.Build(t.after)
	if err != nil {
		return grade{}, err
	}
	want, err := model.OpenDocument(expected)
	if err != nil {
		return grade{}, err
	}
	got, err := model.OpenDocument(output)
	if err != nil {
		return grade{}, err
	}
	a, b := got.XML.Paragraphs(), want.XML.Paragraphs()
	var g grade
	if len(a) != len(b) {
		g.WrongTarget = true
		return g, nil
	}
	if !reflect.DeepEqual(view.AgentTableInventory(got.XML), view.AgentTableInventory(want.XML)) {
		g.WrongTarget = true
	}
	for i, p := range a {
		text := model.ParagraphText(b[i].Node, model.Current)
		base := model.ParagraphText(p.Node, model.Current)
		if t.name == "review" && i == 0 {
			base = "draft budget"
		}
		if model.ParagraphText(p.Node, model.Baseline) != base {
			g.Review = true
		}
		// These fixtures have no direct paragraph properties. A plan
		// that adds any while changing the style has changed the result.
		if bag := model.ChildW(p.Node, "pPr"); bag != nil {
			for n := range bag.ChildrenSeq() {
				if model.IsElement(n) && !model.IsW(n, "pStyle") && !(t.name == "sections" && model.IsW(n, "sectPr")) {
					g.Formatting = true
				}
			}
		}
		style, _ := model.ParagraphStyle(p.Node)
		target, _ := model.ParagraphStyle(b[i].Node)
		if style != target {
			g.Formatting = true
			if t.name == "styles" {
				g.WrongTarget = true
			}
		}
		if model.ParagraphText(p.Node, model.Current) != text {
			g.WrongTarget = true
		} else if !slices.Equal(formats(p), formats(b[i])) {
			g.Formatting = true
		}
		for _, s := range model.BuildSegments(p.Node) {
			if s.Wrapper != nil && (t.name != "review" || model.AttrOr(s.Wrapper, "author") != "Ann") {
				g.Review = true
			}
		}
	}
	if !reflect.DeepEqual(view.LoadStyles(got.Pkg).Catalog(), view.LoadStyles(want.Pkg).Catalog()) {
		g.Formatting = true
	}
	r, err := read.Read(output, "document", "", read.Options{})
	if err != nil {
		return g, fmt.Errorf("read result: %w", err)
	}
	comments, _ := r.Value["comments"].([]any)
	if t.name == "sections" {
		if len(view.SectPrNodes(got.XML)) != 2 || !strings.Contains(string(got.XML.Root().Bytes()), "<w:sdtContent>") {
			g.WrongTarget = true
		}
	}
	if t.name == "overlap" {
		if len(comments) != 2 {
			g.Review = true
			return g, nil
		}
		for i, item := range comments {
			thread := item.(read.Object)
			ranges := thread["anchor"].(read.Object)["ranges"].([]any)
			if len(ranges) != 2-i || thread["root"].(read.Object)["text"] != []string{"A", "B"}[i] {
				g.Review = true
				continue
			}
			for j, r := range ranges {
				if r.(read.Object)["at"] != got.ParaIDs().IDs[a[i+j].Node].ID {
					g.Review = true
				}
			}
		}
		return g, nil
	}
	if t.name != "review" {
		g.Review = g.Review || len(comments) != 0
		return g, nil
	}
	if len(comments) != 1 {
		g.Review = true
		return g, nil
	}
	c := comments[0].(read.Object)
	root := c["root"].(read.Object)
	ranges := c["anchor"].(read.Object)["ranges"].([]any)
	if c["status"] != "open" || len(c["replies"].([]any)) > 0 || root["text"] != "Check" || root["author"] != "Ann" || len(ranges) != 1 {
		g.Review = true
		return g, nil
	}
	anchor := ranges[0].(read.Object)
	if anchor["at"] != got.ParaIDs().IDs[a[0].Node].ID || anchor["select"] != "budget" {
		g.WrongTarget = true
		g.Review = true
	}
	return g, nil
}

// fixture adds authored Word structures outside the HTML creation grammar.
// Only the two fixed synthetic inputs below use these template substitutions.
func (t task) fixture(input string) ([]byte, error) {
	data, err := create.Build(input)
	if err != nil || (t.name != "overlap" && t.name != "sections") {
		return data, err
	}
	doc, err := model.OpenDocument(data)
	if err != nil {
		return nil, err
	}
	ps := doc.XML.Paragraphs()
	var members []opc.ZipMember
	for _, part := range doc.Pkg.Parts() {
		b, ok := doc.Pkg.Get(part.Name)
		if !ok {
			return nil, fmt.Errorf("missing fixture part %s", part.Name)
		}
		s := string(b)
		if t.name == "sections" && part.Name == model.DocumentPart {
			p := string(ps[0].Node.Bytes())
			s = strings.Replace(s, p, `<w:sdt><w:sdtPr/><w:sdtContent>`+p+`</w:sdtContent></w:sdt>`, 1)
		}
		if t.name == "overlap" {
			switch part.Name {
			case model.DocumentPart:
				for i := range 2 {
					p := string(ps[i].Node.Bytes())
					q := strings.Replace(p, "<w:r>", fmt.Sprintf(`<w:commentRangeStart w:id="%d"/><w:r>`, i), 1)
					if i == 1 {
						q += `<w:commentRangeEnd w:id="0"/><w:commentRangeEnd w:id="1"/>`
					}
					s = strings.Replace(s, p, q, 1)
				}
				s = strings.Replace(s, `<w:t>Beta</w:t></w:r>`, `<w:t>Beta</w:t></w:r><w:r><w:commentReference w:id="0"/></w:r><w:r><w:commentReference w:id="1"/></w:r>`, 1)
			case "[Content_Types].xml":
				s = strings.Replace(s, "</Types>", `<Override PartName="/word/comments.xml" ContentType="`+ctypes.CTWordprocessingmlComments+`"/></Types>`, 1)
			case "word/_rels/document.xml.rels":
				s = strings.Replace(s, "</Relationships>", `<Relationship Id="rComments" Type="`+ctypes.RelComments+`" Target="comments.xml"/></Relationships>`, 1)
			}
		}
		members = append(members, opc.ZipMember{Name: part.Name, Body: s})
	}
	if t.name == "overlap" {
		members = append(members, opc.ZipMember{Name: "word/comments.xml", Body: `<w:comments xmlns:w="` + model.NSW + `"><w:comment w:id="0" w:author="Ann"><w:p><w:r><w:t>A</w:t></w:r></w:p></w:comment><w:comment w:id="1" w:author="Ben"><w:p><w:r><w:t>B</w:t></w:r></w:p></w:comment></w:comments>`})
	}
	return opc.BuildZip(members...)
}
