package ops

import (
	"math"
	"slices"
	"strconv"
	"strings"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// FormatText is text.format (docxdriver's format_text).
type FormatText struct {
	At          ParagraphAddress `json:"at"`
	Select      string           `json:"select"`
	Occurrence  *Whole           `json:"occurrence" default:"null"`
	Style       *string          `json:"style" default:"null" doc:"Declared character style id."`
	Bold        *bool            `json:"bold" default:"null"`
	Italic      *bool            `json:"italic" default:"null"`
	Underline   *bool            `json:"underline" default:"null"`
	Strike      *bool            `json:"strike" default:"null"`
	Superscript *bool            `json:"superscript" default:"null"`
	Subscript   *bool            `json:"subscript" default:"null"`
	Color       *string          `json:"color" default:"null"`
	Highlight   *HighlightColor  `json:"highlight" default:"null"`
	FontSize    *Points          `json:"font_size" default:"null"`
	Clear       []string         `json:"clear" default:"[]" enum:"bold,italic,underline,strike,superscript,subscript,highlight,color,font_size,style"`
}

// opTextFormat is text.format's entry in the operation table.
var opTextFormat = OpDef{
	Name: "text.format", New: func() Spec { return &FormatText{} },
	Rules: formatTextRules, Normalize: normalizeFormatText,
}

// runProp is one requested direct run property: its w:rPr child and its
// w:val, or clear (removed, so styles supply it again).
type runProp struct {
	name, val string
	clear     bool
}

// requested is the properties the operation asks for (typed.rs
// char_format_properties): false writes an explicit off value, and clear
// wins over a value set in the same operation; superscript and subscript
// share w:vertAlign, the later winning.
func (o *FormatText) requested() []runProp {
	var out []runProp
	put := func(p runProp) {
		for i := range out {
			if out[i].name == p.name {
				out[i] = p
				return
			}
		}
		out = append(out, p)
	}
	for _, b := range []struct {
		name    string
		v       *bool
		on, off string
	}{
		{"b", o.Bold, "1", "0"}, {"i", o.Italic, "1", "0"}, {"u", o.Underline, "single", "none"},
		{"strike", o.Strike, "1", "0"}, {"vertAlign", o.Superscript, "superscript", "baseline"},
		{"vertAlign", o.Subscript, "subscript", "baseline"},
	} {
		if b.v != nil {
			v := b.off
			if *b.v {
				v = b.on
			}
			put(runProp{name: b.name, val: v})
		}
	}
	if o.Highlight != nil {
		put(runProp{name: "highlight", val: string(*o.Highlight)})
	}
	if o.Color != nil {
		put(runProp{name: "color", val: strings.ToUpper(strings.TrimPrefix(*o.Color, "#"))})
	}
	if o.FontSize != nil {
		put(runProp{name: "sz", val: strconv.FormatFloat(math.Max(math.Round(o.FontSize.Float()*2), 1), 'f', -1, 64)})
	}
	if o.Style != nil {
		put(runProp{name: "rStyle", val: *o.Style})
	}
	tags := map[string]string{"style": "rStyle", "bold": "b", "italic": "i", "underline": "u", "strike": "strike", "superscript": "vertAlign",
		"subscript": "vertAlign", "highlight": "highlight", "color": "color", "font_size": "sz"}
	for _, c := range o.Clear {
		if tag, ok := tags[c]; ok {
			put(runProp{name: tag, clear: true})
		}
	}
	return out
}

// changes returns the requested properties run's direct properties do
// not already hold (typed.rs changed_run_properties): a property is held
// when it is absent and cleared, or present once with the requested
// value and no other attribute or content (a themed colour is rewritten).
func changes(run *tree.Node, want []runProp) []runProp {
	rpr := model.ChildW(run, "rPr")
	var out []runProp
	for _, p := range want {
		var nodes []*tree.Node
		if rpr != nil {
			for _, c := range rpr.Elements() {
				if model.IsW(c, p.name) {
					nodes = append(nodes, c)
				}
			}
		}
		held := false
		switch {
		case len(nodes) == 0:
			held = p.clear
		case len(nodes) == 1 && !p.clear:
			n := nodes[0]
			v, has := model.Attr(n, "val")
			same := has && v == p.val
			if p.name == "sz" {
				same = has && sameFontSize(v, p.val)
			}
			if p.name == "b" || p.name == "i" || p.name == "strike" {
				on := !has || v == "1" || v == "true" || v == "on"
				off := has && (v == "0" || v == "false" || v == "off")
				same = (p.val == "1" && on) || (p.val == "0" && off)
			}
			attrs := 0
			for _, a := range n.Attrs() {
				if !strings.HasPrefix(a.Name, "xmlns") {
					attrs++
				}
			}
			held = same && (attrs == 0 || (attrs == 1 && has)) && len(n.Children()) == 0
		}
		if !held {
			out = append(out, p)
		}
	}
	return out
}

// Run applies character formatting to the selected text (typed.rs
// format_text_typed): the span is isolated, and every run in it whose
// direct properties change gets them, recorded as a w:rPrChange with the
// properties before (Reviser.Property; direct mode accepts it). A run
// whose properties already record a pending change keeps that record,
// whose snapshot holds the properties before any pending change (Word's
// rule; docxdriver refuses the operation).
func (o *FormatText) Run(env *Env) error {
	if o.Style != nil && !slices.Contains(o.Clear, "style") && !env.characterStyle(*o.Style) {
		return reject("not_found", "style", "unknown character style %q", *o.Style)
	}
	t, err := env.textTargetOf(o.At)
	if err != nil {
		return err
	}
	cs, ce, _, err := selectOne(t.p, t.id, o.Select, o.Occurrence)
	if err != nil {
		return err
	}
	para := span.Read(t.p)
	s, err := para.Select(model.Current, cs, ce)
	if err != nil {
		return err
	}
	if err := rubyGuard(para, t.id, s, "select"); err != nil {
		return err
	}
	want := o.requested()
	// The runs whose properties change, found before anything is split.
	var touched bool
	for _, g := range para.Segs {
		if g.Start < s.End && g.End > s.Start && g.Run != nil && len(changes(g.Run, want)) > 0 {
			touched = true
			break
		}
	}
	if !touched {
		return nil
	}
	if _, para, err = t.isolate(para, s, "select"); err != nil {
		return err
	}
	var runs []*tree.Node
	for _, g := range para.Segs {
		if g.Start < s.End && g.End > s.Start && g.Run != nil && !slices.Contains(runs, g.Run) {
			runs = append(runs, g.Run)
		}
	}
	for _, run := range runs {
		ch := changes(run, want)
		if len(ch) == 0 {
			continue
		}
		rpr := model.ChildW(run, "rPr")
		if rpr == nil {
			if rpr, err = t.h.EnsureIn(run, docxedit.W("rPr")); err != nil {
				return err
			}
		}
		if _, err := env.Rev.Property(t.h, rpr, func() error { return writeRunProps(t, rpr, ch) }); err != nil {
			return err
		}
	}
	return nil
}

// writeRunProps sets each property in rpr (typed.rs write_run_properties):
// existing elements of its name go, and a set value is placed where the
// schema puts it. A font size is written in the form the size it
// replaces was in, or with none in the form of the part's conformance
// class (heldFontSize).
func writeRunProps(t *textTarget, rpr *tree.Node, ch []runProp) error {
	for _, p := range ch {
		val, held := p.val, false
		for _, c := range slices.Clone(rpr.Elements()) {
			if model.IsW(c, p.name) {
				if p.name == "sz" && !p.clear && !held {
					val, held = heldFontSize(c, p.val), true
				}
				if err := t.h.RemoveNode(c); err != nil {
					return err
				}
			}
		}
		if p.clear {
			continue
		}
		n, err := t.h.EnsureIn(rpr, docxedit.W(p.name))
		if err != nil {
			return err
		}
		if p.name == "sz" && !held {
			val = heldFontSize(n, p.val)
		}
		if err := t.h.SetNodeAttr(n, qualified(rpr, "val"), val); err != nil {
			return err
		}
	}
	return nil
}

// qualified is local in the WordprocessingML namespace as n's scope
// spells it.
func qualified(n *tree.Node, local string) string {
	if p, _, ok := strings.Cut(n.Name(), ":"); ok {
		return p + ":" + local
	}
	return local
}

// sameFontSize reports whether held, a w:sz's w:val (half points or a
// universal measure, read in twips: model.HpsMeasure), is the size
// want, a count of half points.
func sameFontSize(held, want string) bool {
	h, ok := model.HpsMeasure(held)
	w, wok := model.ParseI64(want)
	return ok && wok && w >= 0 && w <= math.MaxInt64/model.TwipsPerHalfPoint && h == w*model.TwipsPerHalfPoint
}

// heldFontSize is the w:val to write for a font size of want half points
// (a count) on w:sz element c, or on the one it replaces: want in the
// form c's value is in, or with none the form of the part's conformance
// class (model.FormatHalfPoints).
func heldFontSize(c *tree.Node, want string) string {
	w, ok := model.ParseI64(want)
	if !ok {
		return want
	}
	cur, has := model.Attr(c, "val")
	return model.FormatHalfPoints(cur, has, model.IsStrict(c), w)
}
