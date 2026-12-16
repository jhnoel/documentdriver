package ops

import (
	"errors"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// FormatParagraph is paragraph.format (docxdriver's format_paragraph).
type FormatParagraph struct {
	At              ParagraphTargets `json:"at" doc:"One address or a nonempty list. Group aliases expand in a list."`
	Style           *string          `json:"style" default:"null"`
	Alignment       *string          `json:"alignment" default:"null" enum:"left,center,right,justify=both" schema:"w:ST_Jc"`
	IndentLeft      *SignedPoints    `json:"indent_left" default:"null"`
	IndentRight     *SignedPoints    `json:"indent_right" default:"null"`
	FirstLineIndent *SignedPoints    `json:"first_line_indent" doc:"Signed first-line offset: negative means hanging; zero explicitly disables it."`
	SpaceBefore     *Points          `json:"space_before" default:"null"`
	SpaceAfter      *Points          `json:"space_after" default:"null"`
	LineSpacing     *LineSpacing     `json:"line_spacing" default:"null"`
	Clear           []string         `json:"clear" default:"[]"`
}

// opParagraphFormat is paragraph.format's entry in the operation table.
var opParagraphFormat = OpDef{
	Name: "paragraph.format", Oracle: "format_paragraph", New: func() Spec { return &FormatParagraph{} },
	Rules: formatParagraphRules,
}

// paragraph resolves a paragraph address of the main document: an id as
// read shows it ("0A1B2C3D", "0A1B2C3D~2") or an alias. A paragraph an
// earlier operation joined away is not_found, naming its survivor; so is
// one read does not show (hiddenParagraph).
func (env *Env) paragraph(at ParagraphAddress) (*tree.Node, string, error) {
	id := string(at)
	reg := env.WS.Registry()
	if at.IsAlias() {
		v, err := reg.Alias(strings.TrimPrefix(id, "$"))
		if err != nil {
			return nil, "", reject("not_found", "at", "%s", err.Error())
		}
		id = v
	}
	id = strings.ToUpper(id)
	if p, ok := reg.Paragraph(id); ok {
		if err := hiddenParagraph(p, id); err != nil {
			return nil, "", err
		}
		return p, id, nil
	}
	if s, ok := reg.Joined(id); ok {
		return nil, "", reject("not_found", "at", "paragraph %s was joined into %s by an earlier operation", id, s)
	}
	return nil, "", reject("not_found", "at", "paragraph not found: %s", id)
}

// pprState is the modelled paragraph-property state (typed.rs PPrState).
// left and right are the margins in twips, read from the name the
// part's conformance class writes them under (w:left and w:right in a
// Transitional part, w:start and w:end in a Strict one: model.Side) or,
// without it, the other (marginState); leftForms and rightForms are the
// margin's other attributes as they stand (w:start beside w:left, the
// character units), "" for none, so a margin written in another form is
// a change even where its twips are the same. jc is the alignment as
// the part spells it (start for left in a Strict part).
type pprState struct {
	style, jc                       *string
	firstLineChars, hangingChars    *int64
	firstLine, hanging, left, right *int64
	leftForms, rightForms           string
	spaceBefore, spaceAfter, line   *int64
	lineRule                        *string
}

// attrInt returns node n's attribute local as an integer pointer, or nil.
func attrInt(n *tree.Node, local string) *int64 {
	if n == nil {
		return nil
	}
	v, ok := model.Attr(n, local)
	if !ok {
		return nil
	}
	i, err := strconv.ParseInt(v, 10, 64)
	if err != nil {
		return nil
	}
	return &i
}

// attrStr returns node n's attribute local as a string pointer, or nil.
func attrStr(n *tree.Node, local string) *string {
	if n == nil {
		return nil
	}
	if v, ok := model.Attr(n, local); ok {
		return &v
	}
	return nil
}

// readPPr returns the formatting state of paragraph p's properties.
func readPPr(p *tree.Node) pprState {
	var s pprState
	ppr := model.ChildW(p, "pPr")
	if ppr == nil {
		return s
	}
	s.style = attrStr(model.ChildW(ppr, "pStyle"), "val")
	s.jc = attrStr(model.ChildW(ppr, "jc"), "val")
	ind := model.ChildW(ppr, "ind")
	s.firstLineChars, s.hangingChars = attrInt(ind, "firstLineChars"), attrInt(ind, "hangingChars")
	s.firstLine, s.hanging = attrTwips(ind, "firstLine"), attrTwips(ind, "hanging")
	s.left, s.leftForms = marginState(ind, model.Side(p, "left"))
	s.right, s.rightForms = marginState(ind, model.Side(p, "right"))
	sp := model.ChildW(ppr, "spacing")
	s.spaceBefore, s.spaceAfter, s.line = attrTwips(sp, "before"), attrTwips(sp, "after"), attrTwips(sp, "line")
	s.lineRule = attrStr(sp, "lineRule")
	return s
}

// marginState returns the margin local w:ind element ind (nil for none)
// states in twips (attrTwips: a universal measure read to the twip),
// from local (left or right, or in a Strict part start or end) or,
// without it, the margin's other name, and its other attributes
// (otherIndentForms) as they stand, "" for none.
func marginState(ind *tree.Node, local string) (*int64, string) {
	if ind == nil {
		return nil, ""
	}
	v := attrTwips(ind, local)
	var forms strings.Builder
	for _, other := range otherIndentForms[local] {
		if a, ok := model.Attr(ind, other); ok {
			forms.WriteString(other + "=" + a + " ")
			if v == nil && (other == "start" || other == "end" || other == "left" || other == "right") {
				v = attrTwips(ind, other)
			}
		}
	}
	return v, forms.String()
}

// attrTwips returns length attribute local of node n (nil for none) in
// twips (model.TwipsMeasure: twips or a universal measure read to the
// twip), or nil when it is absent or in neither form.
func attrTwips(n *tree.Node, local string) *int64 {
	if n == nil {
		return nil
	}
	v, ok := model.Attr(n, local)
	if !ok {
		return nil
	}
	t, ok := model.TwipsMeasure(v)
	if !ok {
		return nil
	}
	return &t
}

// setLength sets attribute local of a w:ind or w:spacing element c to
// v: a character unit (leftChars and the like) as the integer, a length
// in twips through model.FormatTwips (kept as stored when it already
// reads as v; else in the form it is held in, or with none in the
// form of the part's conformance class); an attribute already holding
// the value is not touched.
func setLength(h *core.Handle, c *tree.Node, local string, v int64) error {
	cur, has := model.Attr(c, local)
	value := strconv.FormatInt(v, 10)
	if !strings.HasSuffix(local, "Chars") {
		value = model.FormatTwips(cur, has, model.IsStrict(c), v)
	}
	if has && cur == value {
		return nil
	}
	return h.SetNodeAttr(c, qname(c, local), value)
}

// eqS reports whether two optional strings are equally present and equal.
func eqS(a, b *string) bool { return a == nil && b == nil || a != nil && b != nil && *a == *b }

// eqI reports whether two optional integers are equally present and equal.
func eqI(a, b *int64) bool { return a == nil && b == nil || a != nil && b != nil && *a == *b }

// equal reports whether two formatting states agree on all fields.
func (s pprState) equal(t pprState) bool {
	return eqS(s.style, t.style) && eqS(s.jc, t.jc) && eqI(s.firstLineChars, t.firstLineChars) &&
		eqI(s.hangingChars, t.hangingChars) && eqI(s.firstLine, t.firstLine) && eqI(s.hanging, t.hanging) &&
		eqI(s.left, t.left) && eqI(s.right, t.right) && s.leftForms == t.leftForms && s.rightForms == t.rightForms &&
		eqI(s.spaceBefore, t.spaceBefore) &&
		eqI(s.spaceAfter, t.spaceAfter) && eqI(s.line, t.line) && eqS(s.lineRule, t.lineRule)
}

// target is para_format_target: the state after the request, in the
// names of the conformance class strict says the paragraph's part is
// in (an alignment of left is start in a Strict part: model.SideIn).
// An alignment the paragraph already has under its other name (start
// for left, as read shows it: model.SideOf) is kept.
func (o *FormatParagraph) target(cur pprState, strict bool) pprState {
	t := cur
	if o.Style != nil {
		t.style = new(*o.Style)
	}
	if o.Alignment != nil {
		a := *o.Alignment
		if a == "justify" {
			a = "both"
		}
		if cur.jc == nil || model.SideOf(*cur.jc) != model.SideOf(a) {
			t.jc = new(model.SideIn(strict, a))
		}
	}
	if o.IndentLeft != nil {
		t.left, t.leftForms = new(int64(*o.IndentLeft)), ""
	}
	if o.IndentRight != nil {
		t.right, t.rightForms = new(int64(*o.IndentRight)), ""
	}
	if o.FirstLineIndent != nil {
		v := int64(*o.FirstLineIndent)
		t.firstLineChars, t.hangingChars, t.firstLine, t.hanging = nil, nil, nil, nil
		if v >= 0 {
			t.firstLine = &v
		} else {
			t.hanging = new(-v)
		}
	}
	if o.SpaceBefore != nil {
		t.spaceBefore = new(int64(*o.SpaceBefore))
	}
	if o.SpaceAfter != nil {
		t.spaceAfter = new(int64(*o.SpaceAfter))
	}
	if l := o.LineSpacing; l != nil {
		switch l.Mode {
		case "multiple":
			// Without a w:lineRule the line is a multiple already.
			t.line = new(int64(lineUnits(l.Multiple)))
			if cur.line == nil || cur.lineRule != nil {
				t.lineRule = new("auto")
			}
		case "exact":
			t.line, t.lineRule = new(int64(l.Points)), new("exact")
		case "at_least":
			t.line, t.lineRule = new(int64(l.Points)), new("atLeast")
		}
	}
	for _, c := range o.Clear {
		switch c {
		case "style":
			t.style = nil
		case "alignment":
			t.jc = nil
		case "indent_left":
			t.left, t.leftForms = nil, ""
		case "indent_right":
			t.right, t.rightForms = nil, ""
		case "first_line_indent":
			t.firstLine, t.hanging, t.firstLineChars, t.hangingChars = nil, nil, nil, nil
		case "space_before":
			t.spaceBefore = nil
		case "space_after":
			t.spaceAfter = nil
		case "line_spacing":
			t.line, t.lineRule = nil, nil
		}
	}
	return t
}

// checkStored refuses an indent or a line spacing outside Word's range
// unless it is the one the paragraph holds, cur (Rule.Stored): read shows
// a stored one whatever its size, so sent back it is kept.
func (o *FormatParagraph) checkStored(cur pprState) error {
	firstLine := cur.firstLine
	if cur.hanging != nil {
		firstLine = new(-*cur.hanging)
	}
	for _, x := range []struct {
		v     *SignedPoints
		cur   *int64
		field string
	}{{o.IndentLeft, cur.left, "indent_left"}, {o.IndentRight, cur.right, "indent_right"}, {o.FirstLineIndent, firstLine, "first_line_indent"}} {
		if x.v == nil {
			continue
		}
		if err := beyondStored(int64(*x.v), -maxLength, maxLength, x.cur, x.field, indentMsg); err != nil {
			return err
		}
	}
	l := o.LineSpacing
	if l == nil {
		return nil
	}
	rule := "auto"
	if cur.lineRule != nil {
		rule = *cur.lineRule
	}
	const field = "line_spacing.value"
	if l.Mode == "multiple" {
		kept := cur.line != nil && rule == "auto" && lineUnits(l.Multiple) == float64(*cur.line)
		if badMultiple(l.Multiple) && !kept {
			return reject("invalid_operation", field, "%s", lineMultipleMsg)
		}
		return nil
	}
	var line *int64
	if rule == map[string]string{"exact": "exact", "at_least": "atLeast"}[l.Mode] {
		line = cur.line
	}
	return beyondStored(int64(l.Points), 0, maxLength, line, field, lineSpacingMsg)
}

// cancelChars records in t, the state after the request, the zero
// character unit each indent the request sets needs where the paragraph
// inherits a nonzero one (chars, from view.InheritedIndentChars, in
// Transitional names): the written indent's own forms are then that
// zero alone (Word's way to let twips override a style's character
// indent), named as the conformance class strict says the part is in
// spells it, so a paragraph already holding it is unchanged.
func (o *FormatParagraph) cancelChars(t *pprState, chars []string, strict bool) {
	zero := func(name string) *int64 {
		if slices.Contains(chars, name) {
			return new(int64(0))
		}
		return nil
	}
	if o.IndentLeft != nil && slices.Contains(chars, "leftChars") {
		t.leftForms = model.SideIn(strict, "leftChars") + "=0 "
	}
	if o.IndentRight != nil && slices.Contains(chars, "rightChars") {
		t.rightForms = model.SideIn(strict, "rightChars") + "=0 "
	}
	if o.FirstLineIndent != nil {
		t.firstLineChars, t.hangingChars = zero("firstLineChars"), zero("hangingChars")
	}
}

// paragraphStyleExists reports whether the styles part declares a
// paragraph style with id (layout.rs paragraph_style_exists).
func (env *Env) paragraphStyleExists(snap *model.Package, id string) bool {
	x, ok := env.part(snap.StylesPartName())
	if !ok {
		return false
	}
	found := false
	x.Root().Walk(func(n *tree.Node) bool {
		if found {
			return false
		}
		if model.IsW(n, "style") && model.AttrOr(n, "styleId") == id {
			t, ok := model.Attr(n, "type")
			found = !ok || t == "paragraph"
		}
		return true
	})
	return found
}

// Run formats the addressed paragraphs (typed.rs format_paragraph_typed): its style,
// alignment, indentation and spacing, recorded as a w:pPrChange with the
// paragraph's base properties before the change; direct mode accepts it.
// A paragraph with a pending w:pPrChange is refused, as is a style the
// document does not declare.
func (o *FormatParagraph) Run(env *Env) error {
	if _, _, err := env.Main(); err != nil {
		return err
	}
	if o.Style != nil {
		if _, fault := env.readStyles(); fault != "" {
			return styleUnreadable("style", *o.Style, fault)
		}
		if !env.paragraphStyleExists(env.ReadModel(), *o.Style) {
			return reject("not_found", "style", "style %q is not a declared paragraph style — paragraph.format requires an existing paragraph style", *o.Style)
		}
	}
	seen := make(map[ParagraphAddress]bool, len(o.At.Items))
	for i, at := range o.At.Items {
		if seen[at] {
			continue
		}
		seen[at] = true
		if err := o.formatOne(env, at); err != nil {
			if r, ok := errors.AsType[*Rejection](err); ok && r.Field == "at" && o.At.List {
				if len(o.At.Origins) > 0 {
					i = o.At.Origins[i]
				}
				r.Field = cli.Index("at", i)
			}
			return err
		}
	}
	return nil
}

// formatOne applies the same direct or tracked change used by scalar plans.
func (o *FormatParagraph) formatOne(env *Env, at ParagraphAddress) error {
	part, p, id, err := env.storyParagraph(at, storyChrome|storyNote, "paragraph.format")
	if err != nil {
		return err
	}
	if ppr := model.ChildW(p, "pPr"); ppr != nil && model.ChildW(ppr, "pPrChange") != nil {
		return reject("operation_failed", "at", "blocked in paragraph %s: the paragraph already has a pending format change (w:pPrChange) — incompatible with a new change; accept or reject it before formatting again", id)
	}
	cur := readPPr(p)
	want := o.target(cur, model.IsStrict(p))
	if err := o.checkStored(cur); err != nil {
		return err
	}
	var chars []string
	if o.IndentLeft != nil || o.IndentRight != nil || o.FirstLineIndent != nil {
		style := ""
		if want.style != nil {
			style = *want.style
		}
		chars = view.LoadStyles(env.ReadModel()).InheritedIndentChars(style, want.style != nil)
		o.cancelChars(&want, chars, model.IsStrict(p))
	}
	if want.equal(cur) {
		return nil
	}
	h, err := env.WS.Core().Range(part, "paragraph "+id, p, p)
	if err != nil {
		return err
	}
	ppr, err := h.EnsureIn(p, docxedit.W("pPr"))
	if err != nil {
		return err
	}
	if _, err := env.Rev.Property(h, ppr, func() error { return applyPPr(h, ppr, cur, want, chars) }); err != nil {
		return err
	}
	return nil
}

// applyPPr rewrites the modelled children of ppr from cur to want
// (typed.rs apply_para_format); new children go where the schema puts
// them. An indent written takes the other forms of the same indent
// with it and cancels a character unit the paragraph inherits
// (writtenIndentForm, chars from view.InheritedIndentChars); a left or
// right indent cleared takes its strict and character-unit forms with
// it (otherIndentForms). Each margin is written only when it changes,
// so the other keeps its form, under the name the part's conformance
// class gives it (model.Side: w:start and w:end in a Strict part).
func applyPPr(h *core.Handle, ppr *tree.Node, cur, want pprState, chars []string) error {
	val := func(local string, v *string) error {
		if v == nil {
			if c := model.ChildW(ppr, local); c != nil {
				return h.RemoveNode(c)
			}
			return nil
		}
		c, err := h.EnsureIn(ppr, docxedit.W(local))
		if err != nil {
			return err
		}
		return h.SetNodeAttr(c, qname(ppr, "val"), *v)
	}
	if !eqS(cur.style, want.style) {
		if err := val("pStyle", want.style); err != nil {
			return err
		}
	}
	if !eqS(cur.jc, want.jc) {
		if err := val("jc", want.jc); err != nil {
			return err
		}
	}
	type attr struct {
		local string
		v     *int64
		s     *string
	}
	set := func(local string, attrs []attr) error {
		c, err := h.EnsureIn(ppr, docxedit.W(local))
		if err != nil {
			return err
		}
		for _, a := range attrs {
			name := qname(ppr, a.local)
			switch {
			case a.v != nil:
				err = setLength(h, c, a.local, *a.v)
			case a.s != nil:
				err = h.SetNodeAttr(c, name, *a.s)
			default:
				for _, x := range c.Attrs() {
					if x.Name == a.local || strings.HasSuffix(x.Name, ":"+a.local) {
						err = h.RemoveNodeAttr(c, x.Name)
					}
				}
			}
			if err != nil {
				return err
			}
			switch {
			case local != "ind":
			case a.v != nil:
				err = writtenIndentForm(h, c, a.local, chars)
			case a.local == "left" || a.local == "right" || a.local == "start" || a.local == "end":
				err = removeOtherIndentForms(h, c, a.local)
			}
			if err != nil {
				return err
			}
		}
		if len(c.Attrs()) == 0 {
			return h.RemoveNode(c)
		}
		return nil
	}
	if !eqI(cur.firstLine, want.firstLine) || !eqI(cur.hanging, want.hanging) ||
		!eqI(cur.firstLineChars, want.firstLineChars) || !eqI(cur.hangingChars, want.hangingChars) {
		if err := set("ind", []attr{{"firstLineChars", want.firstLineChars, nil}, {"hangingChars", want.hangingChars, nil},
			{"firstLine", want.firstLine, nil}, {"hanging", want.hanging, nil}}); err != nil {
			return err
		}
	}
	if !eqI(cur.left, want.left) || cur.leftForms != want.leftForms {
		if err := set("ind", []attr{{model.Side(ppr, "left"), want.left, nil}}); err != nil {
			return err
		}
	}
	if !eqI(cur.right, want.right) || cur.rightForms != want.rightForms {
		if err := set("ind", []attr{{model.Side(ppr, "right"), want.right, nil}}); err != nil {
			return err
		}
	}
	if !eqI(cur.spaceBefore, want.spaceBefore) || !eqI(cur.spaceAfter, want.spaceAfter) ||
		!eqI(cur.line, want.line) || !eqS(cur.lineRule, want.lineRule) {
		if err := set("spacing", []attr{{"before", want.spaceBefore, nil}, {"after", want.spaceAfter, nil},
			{"line", want.line, nil}, {"lineRule", nil, want.lineRule}}); err != nil {
			return err
		}
	}
	return nil
}

// qname is the qualified name of WordprocessingML attribute local at n:
// in the prefix bound to n's own WordprocessingML namespace (Strict in
// a Strict part), else to the Transitional one, else w.
func qname(n *tree.Node, local string) string {
	if docxedit.WML.Has(n) {
		if p, ok := n.LookupNamespace(n.Space()); ok && p != "" {
			return p + ":" + local
		}
	}
	if p, ok := n.LookupNamespace(model.NSW); ok && p != "" {
		return p + ":" + local
	}
	return "w:" + local
}
