package main

import (
	"fmt"
	"reflect"
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/docx/view"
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
		specs = append(specs, &ops.ReplaceText{At: addr(1), Select: "red", Occurrence: new(uint32(2)), With: "blue"})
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
				if model.IsElement(n) && !model.IsW(n, "pStyle") {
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
