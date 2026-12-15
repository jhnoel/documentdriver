package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// The sheet.duplicate kernels: pure, strings in and out.

// DuplicateSheetXML returns a worksheet's text (src, as edit.Sheet.Text
// gives it) as its copy stores it: every sheetView loses tabSelected
// (the copy's tab is not selected; the source keeps its own) and
// sheetPr loses codeName (a code name is unique in a workbook; Excel
// gives a sheet without one a name of its own when it needs one).
// Nothing else changes: the walk stops at sheetData, whose bytes and
// everything after them are copied as they are, so the cost is the
// head of the sheet plus one copy. Errors: markup xmlscan cannot lex,
// and an element before sheetData that does not close.
func DuplicateSheetXML(src string) (string, error) {
	var edits []xmlscan.Edit
	depth := 0
	inViews := false
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return "", err
		}
		i = t.End
		switch t.Kind {
		case xmlscan.EndTag:
			depth--
			if depth == 1 {
				inViews = false
			}
			continue
		case xmlscan.StartTag, xmlscan.EmptyTag:
		default:
			continue
		}
		local := t.Local(src)
		var drop string
		switch {
		case depth == 1 && local == "sheetData":
			return xmlscan.Apply(src, edits)
		case depth == 1 && local == "sheetPr":
			drop = "codeName"
		case depth == 2 && inViews && local == "sheetView":
			drop = "tabSelected"
		}
		if drop != "" {
			if _, ok := xmlscan.FindAttr(src, t, drop); ok {
				tag, err := xmlscan.EditTag(src, t, xmlscan.AttrEdit{Name: drop, Remove: true})
				if err != nil {
					return "", err
				}
				edits = append(edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: tag})
			}
		}
		if t.Kind != xmlscan.StartTag {
			continue
		}
		switch {
		case depth == 0, depth == 1 && local == "sheetViews":
			inViews = depth == 1
			depth++
		case depth == 1, depth == 2 && inViews:
			// Another top-level element, or a sheetView's content: skipped
			// whole (pane and selection change nothing).
			_, end, err := xmlscan.ElementEnd(src, t)
			if err != nil {
				return "", err
			}
			i = end
		default:
			depth++
		}
	}
	return xmlscan.Apply(src, edits)
}

// DuplicateNameText returns the formula of a sheet-scoped defined name
// of sheet from as its copy on sheet to stores it: every reference
// qualified by from alone (Budget!A1, 'Budget'!$A$1:$C$9, Budget!Name)
// names to instead, so that the copy's print area, filter range and
// other names point at the copy, as Excel copies them. A 3-D span
// (Jan:Budget!A1), a reference to another workbook and text in strings
// stay as they are. ok is false when text does not lex cleanly
// (formula.Validate) and names from in its bytes, and when the rewrite
// would not read back as the same references (the caller refuses);
// text that does not lex and does not name from is returned as it is.
func DuplicateNameText(text, from, to string) (string, bool) {
	if formula.Validate(text) != nil {
		if nameInBytes(text, from) {
			return "", false
		}
		return text, true
	}
	toks := formula.Lex(text)
	var b strings.Builder
	changed := 0
	for _, t := range toks {
		if t.Kind == formula.Ref || t.Kind == formula.Name || t.Kind == formula.Func {
			p, rest, ok := formula.SplitQualified(t.Text)
			if ok && p.HasSheet() && !p.HasBook && !p.ThreeD() && strings.EqualFold(p.First, from) {
				b.WriteString(formula.SheetPrefix(to, ""))
				b.WriteString(rest)
				changed++
				continue
			}
		}
		b.WriteString(t.Text)
	}
	if changed == 0 {
		return text, true
	}
	out := b.String()
	// The rewrite must lex into the same tokens, the renamed ones now
	// qualified by to alone.
	again := formula.Lex(out)
	if formula.Validate(out) != nil || len(again) != len(toks) {
		return "", false
	}
	for k, t := range again {
		if t.Kind != toks[k].Kind {
			return "", false
		}
	}
	return out, true
}
