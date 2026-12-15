package model

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// strictSides maps each Transitional name of a leading or trailing side
// to the name Strict (ISO/IEC 29500-1 Strict) gives it. The pinned
// Transitional schema (wml.xsd of OfficeOpenXML-XMLSchema-
// Transitional.zip, see internal/ooxml/schema) declares both names in
// one type wherever they occur: the attributes of CT_Ind (left and
// start, right and end, leftChars and startChars, rightChars and
// endChars), the children of CT_TblBorders, CT_TcBorders, CT_TblCellMar
// and CT_TcMar (left and start, right and end), and the values of ST_Jc,
// ST_JcTable and ST_TabJc (the same). The Strict files of the docx
// corpus (tdf82065_Ind_start_strict.docx, tdf79272_strictDxa.docx,
// tdf116410.docx, strict.docx), saved by Word, use only the Strict
// names; Word's Strict files keep w:pgMar's w:left and w:right, which
// have no other name.
var strictSides = map[string]string{
	"left": "start", "right": "end", "leftChars": "startChars", "rightChars": "endChars",
}

// IsStrict reports whether element e is in the Strict WordprocessingML
// namespace: the conformance class whose names a write into its part
// takes.
func IsStrict(e *tree.Node) bool { return e != nil && e.Space() == NSStrictW }

// Side returns the name the conformance class of element e gives the
// side, attribute or value name (left, right, leftChars, rightChars,
// as the Transitional vocabulary spells them): the Strict name in a
// Strict part (strictSides), name itself otherwise.
func Side(e *tree.Node, name string) string { return SideIn(IsStrict(e), name) }

// SideIn is Side for a part whose class is known: strict for the Strict
// one.
func SideIn(strict bool, name string) string {
	if s, ok := strictSides[name]; ok && strict {
		return s
	}
	return name
}

// SideOf returns the Transitional name of side, attribute or value name
// when it is one of the Strict names Side writes (start for left, end
// for right, startChars and endChars), name itself otherwise: the name
// a reader resolves whatever class the part is in.
func SideOf(name string) string {
	for t, s := range strictSides {
		if s == name {
			return t
		}
	}
	return name
}

// NewTwips is the value to write for a new length of v twips (an
// attribute that holds none) on element e or in e's part: v in the form
// of the part's conformance class (FormatTwips with no stored value:
// in a Strict part a universal measure in points, as Word's Strict
// files write lengths; else the count of twips).
func NewTwips(e *tree.Node, v int64) string { return FormatTwips("", false, IsStrict(e), v) }
