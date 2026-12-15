package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// RunFormat is a run's formatting as the markup view resolves it: the
// character style read shows (CharacterStyle, "" for none), each toggle
// with whether a setter switched it off, the vertical alignment
// ("superscript", "subscript", "baseline" or ""), the highlight's
// palette name, and colour, size (twips, model.HpsMeasure) and font
// when set.
type RunFormat struct {
	CharacterStyle                              string
	Bold, Italic, Underline, Strike             bool
	BoldOff, ItalicOff, UnderlineOff, StrikeOff bool
	Vert                                        string
	Highlight                                   string
	Color                                       uint32
	HasColor                                    bool
	Size                                        uint32
	HasSize                                     bool
	Font                                        string
	HasFont                                     bool
}

// ResolvedRun is the formatting run resolves to in the markup view:
// document defaults, its paragraph's style, its character style and its
// direct properties, the last setter winning. read shows these values
// where it names no style, so they are what the run shows there.
func (s *Styles) ResolvedRun(run *tree.Node) RunFormat {
	f := s.runFormat(run, false)
	out := RunFormat{
		CharacterStyle: s.shownCharacterStyle(model.ChildW(run, "rPr")),
		Bold:           f.bold, Italic: f.italic, Underline: f.underline, Strike: f.strike,
		BoldOff: f.resets&resetBold != 0 && !f.bold, ItalicOff: f.resets&resetItalic != 0 && !f.italic,
		UnderlineOff: f.resets&resetUnderline != 0 && !f.underline, StrikeOff: f.resets&resetStrike != 0 && !f.strike,
		Highlight: f.highlight, Color: f.color, HasColor: f.hasColor, Size: f.size, HasSize: f.hasSize, Font: f.font, HasFont: f.hasFont,
	}
	switch {
	case f.vert == superscript:
		out.Vert = "superscript"
	case f.vert == subscript:
		out.Vert = "subscript"
	case f.resets&resetBaseline != 0:
		out.Vert = "baseline"
	}
	return out
}

// InheritedParagraph is the paragraph CSS read resolves for a paragraph
// of style id before its own properties: the document defaults, then
// the style's w:basedOn chain. has false is a paragraph naming no style,
// which takes the default paragraph style when there is one. The map is
// the caller's.
func (s *Styles) InheritedParagraph(id string, has bool) map[string]string {
	return s.ResolvedParagraph(id, has, nil)
}

// ResolvedParagraph is the paragraph CSS read resolves for a paragraph
// of style id (has as for InheritedParagraph) whose own properties are
// ppr (a w:pPr, nil for none): InheritedParagraph's, then ppr's, the
// indents resolved attribute by attribute. The map is the caller's.
func (s *Styles) ResolvedParagraph(id string, has bool, ppr *tree.Node) map[string]string {
	m := map[string]string{}
	if !has {
		id, has = s.def, s.hasDef
	}
	s.paragraphCascade(id, has, ppr, m)
	return m
}

// ResolvedIndentChars is the data-indent-chars read shows for a
// paragraph of style id (has as for InheritedParagraph) whose own
// properties are ppr (nil for none): the character-unit indents in
// effect, "" for none (indentState.charsAttr).
func (s *Styles) ResolvedIndentChars(id string, has bool, ppr *tree.Node) string {
	if !has {
		id, has = s.def, s.hasDef
	}
	st := s.paragraphCascade(id, has, ppr, map[string]string{})
	return st.charsAttr()
}

// InheritedIndentChars returns the character-unit indent attributes
// (leftChars, rightChars, firstLineChars, hangingChars; the strict
// startChars and endChars count as the first two) that a paragraph of style id (has as for
// InheritedParagraph) inherits nonzero from the document defaults and
// the style's chain: each overrides the twips form of its indent unless
// the paragraph's own w:ind sets it to zero.
func (s *Styles) InheritedIndentChars(id string, has bool) []string {
	if !has {
		id, has = s.def, s.hasDef
	}
	st := s.paragraphCascade(id, has, nil, map[string]string{})
	var out []string
	for i, names := range indentCharsNames {
		if st.chars[i] != 0 {
			out = append(out, names[0])
		}
	}
	return out
}
