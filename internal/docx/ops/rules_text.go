package ops

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// canonicalLaTeX is replace_equation's LaTeX in the canonical form the
// plan's canonical JSON holds (math.CanonicalLaTeX), or why it is not an
// equation the engine can write. The docx CLI takes equations as LaTeX
// only (docxdriver's replace_equation took MathML).
//
// The grammar is display math unless display is false. With display
// unset the operation keeps the target equation's form, which is known
// only when the plan is applied, so the plan accepts what display math
// accepts (a superset: it adds lines separated by \\ at the top level);
// applying such LaTeX to an inline equation is refused then.
func canonicalLaTeX(e *ReplaceEquation) (string, error) {
	return math.CanonicalLaTeX(e.LaTeX, e.Display == nil || *e.Display)
}

// normalizeEquation canonicalises an equation's LaTeX when it parses.
func normalizeEquation(s Spec) {
	e := s.(*ReplaceEquation)
	if l, err := canonicalLaTeX(e); err == nil {
		e.LaTeX = l
	}
}

// isZero reports whether an optional whole number is present and zero.
func isZero(p *Whole) bool { return p != nil && *p == 0 }

var replaceEquationRules = []Rule{
	ruleX("latex is LaTeX the equation converter reads (display math unless display is false)",
		func(e *ReplaceEquation) (string, string, bool) {
			if _, err := canonicalLaTeX(e); err != nil {
				return err.Error(), "latex", true
			}
			return "", "", false
		}, `{"op":"equation.replace","at":"0000000A","latex":"\\frac{a}"}`),
	rule("equation must be positive (1-based)", "at",
		func(e *ReplaceEquation) bool { return e.At.N != nil && *e.At.N == 0 },
		`{"op":"equation.replace","at":"0000000A/equation:0","latex":"x^2"}`),
}

var deleteEquationRules = []Rule{
	rule("equation must be positive (1-based)", "at",
		func(e *DeleteEquation) bool { return e.At.N != nil && *e.At.N == 0 },
		`{"op":"equation.delete","at":"0000000A/equation:0"}`),
}

var replaceTextRules = []Rule{
	rule("select must be non-empty", "select",
		func(r *ReplaceText) bool { return r.Select == "" },
		`{"op":"text.replace","at":"0000000A","select":"","with":"y"}`),
	rule("occurrence must be positive", "occurrence",
		func(r *ReplaceText) bool { return isZero(r.Occurrence) },
		`{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":0}`),
	rule("occurrence and all exclude each other", "all",
		func(r *ReplaceText) bool { return r.All && r.Occurrence != nil },
		`{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":1,"all":true}`),
}

var replaceParagraphRules = []Rule{
	deleteRule[ReplaceParagraph](true, func(r *ReplaceParagraph) []string { return r.Delete },
		`{"op":"paragraph.replace","at":"0000000A","html":"x","delete":["0000000A/table:1"]}`),
}

var insertTextRules = []Rule{
	rule("text.insert takes with (plain text) or html (text, <footnote> and <endnote>)", "with",
		func(i *InsertText) bool { return i.With == nil && i.HTML == nil },
		`{"op":"text.insert","at":"0000000A","position":"after"}`),
	rule("with and html exclude each other; choose one", "html",
		func(i *InsertText) bool { return i.With != nil && i.HTML != nil },
		`{"op":"text.insert","at":"0000000A","position":"after","with":"y","html":"y"}`),
	rule("select must be non-empty; omit it to insert at the start or end of the paragraph", "select",
		func(i *InsertText) bool { return i.Select != nil && *i.Select == "" },
		`{"op":"text.insert","at":"0000000A","select":"","position":"after","with":"y"}`),
	rule("occurrence must be positive", "occurrence",
		func(i *InsertText) bool { return isZero(i.Occurrence) },
		`{"op":"text.insert","at":"0000000A","select":"x","occurrence":0,"position":"after","with":"y"}`),
	rule("occurrence requires select", "occurrence",
		func(i *InsertText) bool { return i.Occurrence != nil && i.Select == nil },
		`{"op":"text.insert","at":"0000000A","occurrence":1,"position":"after","with":"y"}`),
}

var reviseTextRules = []Rule{
	missing(rule("give at (a paragraph) or all: true (the whole body)", "",
		func(r *ReviseText) bool { return r.At == nil && !r.All },
		`{"op":"text.revise","edits":[{"select":"a","with":"b"}]}`)),
	rule("at and all exclude each other", "all",
		func(r *ReviseText) bool { return r.At != nil && r.All },
		`{"op":"text.revise","at":"0000000A","all":true,"edits":[{"select":"a","with":"b"}]}`),
	rule("within must be non-empty when given", "within",
		func(r *ReviseText) bool { return r.Within != nil && *r.Within == "" },
		`{"op":"text.revise","all":true,"within":"","edits":[{"select":"a","with":"b"}]}`),
	rule("occurrence must be positive", "occurrence",
		func(r *ReviseText) bool { return isZero(r.Occurrence) },
		`{"op":"text.revise","all":true,"within":"w","occurrence":0,"edits":[{"select":"a","with":"b"}]}`),
	rule("occurrence picks a within match; it requires within", "occurrence",
		func(r *ReviseText) bool { return r.Occurrence != nil && r.Within == nil },
		`{"op":"text.revise","all":true,"occurrence":1,"edits":[{"select":"a","with":"b"}]}`),
	rule("edits must list at least one replacement", "edits",
		func(r *ReviseText) bool { return len(r.Edits) == 0 },
		`{"op":"text.revise","all":true,"edits":[]}`),
	ruleX("each edits[N] has a non-empty select, an occurrence of at least 1 when given, and not both all and occurrence",
		func(r *ReviseText) (string, string, bool) {
			for i, e := range r.Edits {
				at := fmt.Sprintf("edits[%d]", i)
				switch {
				case e.Select == "":
					return at + ".select must be non-empty", at + ".select", true
				case isZero(e.Occurrence):
					return at + ".occurrence must be positive", at + ".occurrence", true
				case e.All && e.Occurrence != nil:
					return at + " sets both all and occurrence; choose one", at, true
				}
			}
			return "", "", false
		}, `{"op":"text.revise","all":true,"edits":[{"select":"a","with":"b"},{"select":"c","with":"d","all":true,"occurrence":2}]}`),
}

// formatTextClear are the properties format_text's clear may name.
var formatTextClear = []string{"bold", "italic", "underline", "strike", "superscript", "subscript", "highlight", "color", "font_size", "style"}

var formatTextRules = []Rule{
	rule(fontSizeMsg, "font_size",
		func(f *FormatText) bool { return f.FontSize != nil && !fontSizeStored(*f.FontSize) },
		`{"op":"text.format","at":"0000000A","select":"x","font_size":10.25}`),
	rule("select must be non-empty", "select",
		func(f *FormatText) bool { return f.Select == "" },
		`{"op":"text.format","at":"0000000A","select":"","bold":true}`),
	rule("occurrence must be positive", "occurrence",
		func(f *FormatText) bool { return isZero(f.Occurrence) },
		`{"op":"text.format","at":"0000000A","select":"x","occurrence":0,"bold":true}`),
	rule("superscript and subscript cannot both be enabled", "superscript",
		func(f *FormatText) bool { return isTrue(f.Superscript) && isTrue(f.Subscript) },
		`{"op":"text.format","at":"0000000A","select":"x","superscript":true,"subscript":true}`),
	rule("color must be #RRGGBB", "color",
		func(f *FormatText) bool { return f.Color != nil && !textColor(*f.Color) },
		`{"op":"text.format","at":"0000000A","select":"x","color":"#abcdef"}`),
	rule("text.format requires a property", "",
		func(f *FormatText) bool {
			return f.Style == nil && f.Bold == nil && f.Italic == nil && f.Underline == nil && f.Strike == nil &&
				f.Superscript == nil && f.Subscript == nil && f.Highlight == nil && f.Color == nil &&
				f.FontSize == nil && len(f.Clear) == 0
		}, `{"op":"text.format","at":"0000000A","select":"x"}`),
	ruleX("text.format clear contains an unknown property",
		func(f *FormatText) (string, string, bool) {
			for i, c := range f.Clear {
				if !slices.Contains(formatTextClear, c) {
					return "text.format clear contains an unknown property", fmt.Sprintf("clear[%d]", i), true
				}
			}
			return "", "", false
		}, `{"op":"text.format","at":"0000000A","select":"x","clear":["bold","shadow"]}`),
}

// isTrue reports whether an optional boolean is present and true.
func isTrue(b *bool) bool { return b != nil && *b }

// textColor is format_text's color check: "#" and six uppercase hex
// digits.
func textColor(c string) bool {
	x, ok := strings.CutPrefix(c, "#")
	if !ok || len(x) != 6 {
		return false
	}
	for i := 0; i < len(x); i++ {
		if !isHexDigit(x[i]) {
			return false
		}
	}
	return c == strings.ToUpper(c)
}

// overIndent reports whether an indentation is present and longer, in
// either direction, than Word's largest length.
func overIndent(p *SignedPoints) bool { return p != nil && (*p > maxLength || *p < -maxLength) }

// badIndent returns the first of the three indents overIndent holds for,
// by its field name, or "".
func badIndent(left, right, firstLine *SignedPoints) string {
	switch {
	case overIndent(left):
		return "indent_left"
	case overIndent(right):
		return "indent_right"
	case overIndent(firstLine):
		return "first_line_indent"
	}
	return ""
}

var formatParagraphRules = []Rule{
	ruleX(spacingMsg,
		func(f *FormatParagraph) (string, string, bool) {
			switch {
			case overLength(f.SpaceBefore):
				return spacingMsg, "space_before", true
			case overLength(f.SpaceAfter):
				return spacingMsg, "space_after", true
			}
			return "", "", false
		}, `{"op":"paragraph.format","at":"0000000A","space_before":1600}`),
	stored(ruleX(indentMsg,
		func(f *FormatParagraph) (string, string, bool) {
			field := badIndent(f.IndentLeft, f.IndentRight, f.FirstLineIndent)
			return indentMsg, field, field != ""
		}, `{"op":"paragraph.format","at":"0000000A","indent_left":1584.1}`)),
	stored(ruleX(lineSpacingMsg,
		func(f *FormatParagraph) (string, string, bool) {
			return lineSpacingMsg, "line_spacing.value", f.LineSpacing != nil && f.LineSpacing.Mode != "multiple" && overLength(&f.LineSpacing.Points)
		}, `{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"exact","value":1584.05}}`)),
	stored(ruleX(lineMultipleMsg,
		func(f *FormatParagraph) (string, string, bool) {
			return lineMultipleMsg, "line_spacing.value", f.LineSpacing != nil && f.LineSpacing.Mode == "multiple" && badMultiple(f.LineSpacing.Multiple)
		}, `{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"multiple","value":132.1}}`)),
	rule("style must be non-empty", "style",
		func(f *FormatParagraph) bool { return f.Style != nil && *f.Style == "" },
		`{"op":"paragraph.format","at":"0000000A","style":""}`),
	rule("alignment must be justify, not both", "alignment",
		func(f *FormatParagraph) bool { return f.Alignment != nil && *f.Alignment == "both" },
		`{"op":"paragraph.format","at":"0000000A","alignment":"both"}`),
	rule("invalid alignment", "alignment",
		func(f *FormatParagraph) bool {
			return f.Alignment != nil && !slices.Contains([]string{"left", "center", "right", "justify"}, *f.Alignment)
		}, `{"op":"paragraph.format","at":"0000000A","alignment":"start"}`),
	rule("paragraph.format requires a property", "",
		func(f *FormatParagraph) bool {
			return f.IndentLeft == nil && f.IndentRight == nil && f.FirstLineIndent == nil &&
				f.SpaceBefore == nil && f.SpaceAfter == nil && f.LineSpacing == nil &&
				f.Style == nil && f.Alignment == nil && len(f.Clear) == 0
		}, `{"op":"paragraph.format","at":"0000000A"}`),
}

var insertParagraphRules = []Rule{
	rule(aliasMsg, "as",
		func(p *InsertParagraph) bool { return p.Alias != nil && !cli.ValidAlias(*p.Alias) },
		`{"op":"paragraph.insert","at":"0000000A","position":"after","as":"1st"}`),
	rule("an html list must not be empty", "html",
		func(p *InsertParagraph) bool { return p.HTML.List && len(p.HTML.Items) == 0 },
		`{"op":"paragraph.insert","at":"0000000A","position":"after","html":[]}`),
}

var deleteParagraphsRules = []Rule{
	rule("at must not be empty", "at",
		func(d *DeleteParagraphs) bool { return len(d.At) == 0 },
		`{"op":"paragraph.delete","at":[]}`),
}

// listFormats are the numbering formats set_list writes.
var listFormats = []string{"bullet", "decimal", "lowerLetter", "upperLetter", "lowerRoman", "upperRoman"}

const maxI32 = 1<<31 - 1

// badID reports whether an optional id is zero or above signed 32-bit max.
func badID(p *Whole) bool { return p != nil && (*p == 0 || *p > maxI32) }

// badStart reports whether an optional list start is above the tool's
// limit, signed 32-bit max (Word's own limit is unconfirmed).
func badStart(p *Whole) bool { return p != nil && *p > maxI32 }

// levelProblem is set_list's check of one new list level, at index i.
func levelProblem(i int, l ListLevel) (string, string, bool) {
	at := fmt.Sprintf("levels[%d]", i)
	switch {
	case !slices.Contains(listFormats, l.Format):
		return "invalid list level format, label, start or restart ancestor", at + ".format", true
	case badStart(l.Start):
		return "invalid list level format, label, start or restart ancestor", at + ".start", true
	case l.Label == "" || len(l.Label) > 255:
		return "invalid list level format, label, start or restart ancestor", at + ".label", true
	case l.RestartAfter != nil && l.RestartAfter.Int() >= i:
		return "invalid list level format, label, start or restart ancestor", at + ".restart_after", true
	}
	if field := badIndent(l.IndentLeft, l.IndentRight, l.FirstLineIndent); field != "" {
		return indentMsg, at + "." + field, true
	}
	if msg, bad := model.LevelTextFault(l.Label, i); bad {
		return strconv.Quote(l.Label) + " " + msg, at + ".label", true
	}
	if l.MarkerFont != nil && *l.MarkerFont == "" {
		return "invalid list marker font or six-digit RGB color", at + ".marker_font", true
	}
	if l.MarkerColor != nil && !hexDigits(*l.MarkerColor, 6) {
		return "invalid list marker font or six-digit RGB color", at + ".marker_color", true
	}
	return "", "", false
}

// hexDigits reports whether s is exactly n hexadecimal digits.
func hexDigits(s string, n int) bool {
	if len(s) != n {
		return false
	}
	for i := 0; i < len(s); i++ {
		if !isHexDigit(s[i]) {
			return false
		}
	}
	return true
}

var setListRules = []Rule{
	rule("levels requires a new list with 1..9 definitions covering the selected level", "levels",
		func(l *SetList) bool {
			if l.Levels == nil {
				return false
			}
			n := len(*l.Levels)
			return n == 0 || n > 9 || l.NumID != nil || l.Remove || l.Format != nil || l.Level >= Whole(n)
		}, `{"op":"list.set","at":["0000000A"],"level":1,"levels":[{"format":"decimal","label":"%1."}]}`),
	ruleX("each levels[N] has a valid format, label, start and restart ancestor, indentation in range, a label (the level's text as read shows it in data-level-text) with no % other than %1 up to the level's own number, and a valid marker font and six-digit RGB marker color",
		func(l *SetList) (string, string, bool) {
			if l.Levels == nil {
				return "", "", false
			}
			for i, lv := range *l.Levels {
				if msg, path, bad := levelProblem(i, lv); bad {
					return msg, path, true
				}
			}
			return "", "", false
		}, `{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","marker_color":"red"},{"format":"roman","label":"%2"}]}`),
	ruleX("list.set requires paragraphs, level 0..8, start 0..2147483647 and num_id 1..2147483647",
		func(l *SetList) (string, string, bool) {
			const msg = "list.set requires paragraphs, level 0..8, start 0..2147483647 and num_id 1..2147483647"
			switch {
			case len(l.At) == 0:
				return msg, "at", true
			case l.Level > 8:
				return msg, "level", true
			case badStart(l.Start):
				return msg, "start", true
			case badID(l.NumID):
				return msg, "num_id", true
			}
			return "", "", false
		}, `{"op":"list.set","at":["0000000A"],"num_id":0}`),
	rule("list.set remove cannot be combined with list settings", "remove",
		func(l *SetList) bool {
			return l.Remove && (l.NumID != nil || l.Format != nil || l.Start != nil || l.Level != 0)
		}, `{"op":"list.set","at":["0000000A"],"remove":true,"level":1}`),
	rule("unsupported list.set format", "format",
		func(l *SetList) bool { return l.Format != nil && !slices.Contains(listFormats, *l.Format) },
		`{"op":"list.set","at":["0000000A"],"format":"roman"}`),
	rule("format cannot restyle an existing list; create a new list", "format",
		func(l *SetList) bool { return l.Format != nil && l.NumID != nil },
		`{"op":"list.set","at":["0000000A"],"format":"bullet","num_id":3}`),
}
