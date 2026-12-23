// Package html is the HTML input side of the docx tool, ported from
// docxdriver 0.5.2 (crates/docxdriver-core/src/html input.rs and parse.rs):
// ParseFragment and ParseDocument parse HTML5 with the shared front end
// (internal/htmlx) and lower the supported subset into dialect items.
//
// Errors are written for the agent that reads them; most keep
// docxdriver's wording.
package html

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Opt is an optional value, the port of Rust's Option. The zero value is
// absent. Opt is comparable when T is.
type Opt[T any] struct {
	V  T
	OK bool
}

// Some returns a present Opt holding v.
func Some[T any](v T) Opt[T] { return Opt[T]{V: v, OK: true} }

// VertAlign is superscript or subscript (w:vertAlign).
type VertAlign uint8

// The vertical alignments.
const (
	Superscript VertAlign = iota + 1
	Subscript
)

// DialectTag is the dialect tag for the alignment: "sup" or "sub".
func (v VertAlign) DialectTag() string {
	if v == Superscript {
		return "sup"
	}
	return "sub"
}

// DocxVal is the w:vertAlign value: "superscript" or "subscript".
func (v VertAlign) DocxVal() string {
	if v == Superscript {
		return "superscript"
	}
	return "subscript"
}

// FontFamily is a validated CSS font family name (see ParseFontFamily).
type FontFamily string

// Fmt is the run formatting of one character. Resets holds the explicitly
// disabled properties as bits: bold 1, italic 2, underline 4, strike 8,
// baseline 16.
type Fmt struct {
	CharacterStyle Opt[string]
	Resets         uint8
	Bold           bool
	Italic         bool
	Underline      bool
	Strike         bool
	VertAlign      Opt[VertAlign]
	Highlight      Opt[HighlightColor]
	Color          Opt[uint32]
	FontSize       Opt[uint32] // twips (a stored size read shows may be between half points)
	FontFamily     Opt[FontFamily]
}

// FmtPending is pending run-format revision metadata (w:rPrChange); ID and
// Author are absent for a newly authored change (the engine assigns them).
type FmtPending struct {
	ID     Opt[string]
	Author Opt[string]
}

// WrapID is a revision-wrap identity: absent means not wrapped, a present
// absent ID a new agent-authored wrapper, and a present ID an existing
// revision (Rust's Option<Option<String>>).
type WrapID = Opt[Opt[string]]

// BrKind is the w:br break type as the dialect surfaces it.
type BrKind uint8

// The break kinds.
const (
	BrLine BrKind = iota
	BrPage
	BrColumn
)

// BrKindFromDocx maps a w:br w:type value; anything but page and column
// is a line break.
func BrKindFromDocx(value Opt[string]) BrKind {
	switch {
	case value.OK && value.V == "page":
		return BrPage
	case value.OK && value.V == "column":
		return BrColumn
	}
	return BrLine
}

// BrKindFromDialect maps the dialect's <br type="…"/> value.
func BrKindFromDialect(value Opt[string]) (BrKind, error) {
	switch {
	case !value.OK:
		return BrLine, nil
	case value.V == "page":
		return BrPage, nil
	case value.V == "column":
		return BrColumn, nil
	}
	return BrLine, errorf("unknown break type \"%s\" (expected page or column)", value.V)
}

// DialectType is the dialect type attribute value, absent for a line break.
func (k BrKind) DialectType() Opt[string] {
	switch k {
	case BrPage:
		return Some("page")
	case BrColumn:
		return Some("column")
	}
	return Opt[string]{}
}

// AtomKind is the variant of an Atom.
type AtomKind uint8

// The atom variants.
const (
	AtomChar AtomKind = iota
	AtomBr
	AtomTab
	AtomMilestone
	AtomNote
	AtomEquation
	AtomImage
	// AtomOpaque is a placeholder: existing content the HTML cannot
	// express, by its address (docs/contract.md, section 7).
	AtomOpaque
)

// Atom is one unit of paragraph content (Rust's Atom enum, flattened):
// which fields are meaningful depends on Kind.
//
//   - AtomChar: Text (one or more characters, never a tab or a line
//     end, that share the rest), Fmt, FmtPending, Ins, Del, Link,
//     Field. Rust has one atom per character; a run of them is one atom
//     here, so the items stay proportional to the markup, not to its
//     characters times the atom's size.
//   - AtomBr: Br, Fmt, Ins, Del, Link, Field.
//   - AtomTab: Fmt, Ins, Del, Link, Field.
//   - AtomMilestone: Start, ID (a comment range start or end).
//   - AtomNote: Endnote, NoteID, Inner, Body, Ins, Del.
//   - AtomEquation: Text (the LaTeX), OMML, Ref, InLink, Display (block), Ins, Del.
//   - AtomImage: Src, RID, Width, Height, Alt, Ins, Del, Link, Field.
//   - AtomOpaque: Ref (its address, the paragraph part upper-cased),
//     PlaceholderKind (data-kind, derived), Text (the element's text
//     content, which must be the content's), Src (an <img>'s src, which
//     must name the image read shows there), Image (written as an <img>), Ins, Del, Link, Field.
type Atom struct {
	Kind       AtomKind
	Fmt        Fmt
	FmtPending Opt[FmtPending]
	Br         BrKind
	Ins, Del   WrapID
	Link       Opt[string]
	Field      Opt[string]
	Text       string
	// Seed is the existing run whose properties a new run of this
	// content starts from (a replaced paragraph's run at its place), nil
	// for none. Parsing never sets it.
	Seed *RunSeed
	// *AtomObject holds the fields of milestones, notes, equations and
	// images (nil for the other kinds), so that a run of characters,
	// the common atom, does not carry them.
	*AtomObject
}

// RunSeed is an existing run a new run's properties start from: a copy
// of its w:rPr, changed only where the new formatting differs from what
// the run shows, so properties the HTML does not carry (complex-script
// fonts and sizes, language, proofing) stay and inherited ones stay
// inherited.
type RunSeed struct {
	// RPr is the run's w:rPr, nil when it has none.
	RPr *tree.Node
	// Direct is the formatting RPr sets; Resolved what the run resolves
	// to through the styles. A property of the new formatting equal to
	// either is the run's own and is left as it is.
	Direct, Resolved Fmt
	// Changed marks a seed for content the html changes (not the same
	// unit at the same place): the copy keeps, of what read does not
	// show, only the properties every text of the run's script and
	// language shares (build.KeptForNewText), and a character style
	// only where the html names it.
	Changed bool
}

// AtomObject is the part of an Atom only milestones, notes, equations
// and images have.
type AtomObject struct {
	Start   bool
	ID      string
	Endnote bool
	// NoteID is set on a reference to a note read showed (<sup
	// data-note data-note-id> in document HTML): the id of its note in
	// the document's <aside data-notes>. Body and Inner are then empty.
	NoteID Opt[string]
	Inner  string
	// Body is a note's content as the atoms of one paragraph (Inner is
	// the same content as canonical dialect markup).
	Body []Atom
	OMML string
	// Ref is an equation's or a placeholder's data-ref: the address of
	// the existing content it stands for ("" for a new equation).
	Ref string
	// InLink is the link read's markup has around an equation sent back
	// (Ref), unset for none. The Link of an equation stays unset: new
	// content builds it outside a link.
	InLink Opt[string]
	// PlaceholderKind is a placeholder's data-kind as sent (derived:
	// never checked against the content).
	PlaceholderKind string
	Display         bool
	Src, RID        string
	// Image is set on a placeholder written as an <img> (or <image>):
	// read shows an image that way, and its Src must be read's.
	Image  bool
	Width  Opt[uint32]
	Height Opt[uint32]
	Alt    Opt[string]
}

// ListAttrs is the list membership of a paragraph.
type ListAttrs struct {
	Continuation bool
	// ID is the paragraph's <ol> or <ul>, one per list element.
	ID uint32
	// Level is the list's data-level, or one below its enclosing list's
	// level (0 at the top).
	Level uint32
	// Format is the list's number format (w:numFmt): its data-format, or
	// what its type or <ul> says.
	Format string
	Start  uint32
	// StartSet: the list's start attribute was given.
	StartSet bool
	// Key is the list's data-list: lists of one key are one numbering
	// definition. Absent, the list is a definition of its own.
	Key Opt[string]
	// LevelText is the list's data-level-text: its level's number text
	// (w:lvlText), %n standing for level n's number. Absent, the level
	// text is the template's, or another list's of the definition at
	// this level.
	LevelText Opt[string]
}

// ParaAttrs is paragraph open-tag data. Tag is "p" or "h1".."h6".
type ParaAttrs struct {
	Tag   string
	Class Opt[string]
	// ClassAttr is the attribute Class came from, "data-style" or
	// "class" (a <blockquote> lowers to class Quote), for a refusal to
	// name what the input wrote.
	ClassAttr string
	BreakIns  WrapID
	BreakDel  WrapID
	Num       Opt[string]
	List      Opt[ListAttrs]
	CSS       Opt[string]
	// IndentChars are the character-unit indents of data-indent-chars,
	// checked against CSS (no indent both ways).
	IndentChars Opt[IndentChars]
}

// StyleAttr is the attribute that named the paragraph's style in the
// input, data-style or class, as a refusal names it.
func (a ParaAttrs) StyleAttr() string {
	if a.ClassAttr == "" {
		return "class"
	}
	return a.ClassAttr
}

// ItemKind is the variant of an Item.
type ItemKind uint8

// The item variants.
const (
	ItemParaOpen ItemKind = iota
	ItemParaClose
	ItemAtom
	ItemStruct
)

// Item is a parsed fragment item: a paragraph open (Para), a paragraph
// close, an atom (Atom), or a table-structure token carried verbatim
// (Struct: "table", "/table", "tr", "/tr", "td …", "/td").
type Item struct {
	Kind ItemKind
	// Para is an ItemParaOpen's attributes (nil otherwise): by pointer,
	// since every character run is an Item too.
	Para   *ParaAttrs
	Atom   Atom
	Struct string
	// Table is an opening table, row or cell token's attributes (nil
	// otherwise).
	Table *TableAttrs
}

// TableAttrs are the attributes of a table, row or cell as written:
// a cell's colspan and rowspan, and the style document HTML may give
// any of them (the lowering checks the values).
type TableAttrs struct {
	Colspan, Rowspan Opt[string]
	CSS              Opt[string]
}

// EscapeText escapes &, < and > for element content.
func EscapeText(text string) string {
	if !strings.ContainsAny(text, "&<>") {
		return text
	}
	var b strings.Builder
	b.Grow(len(text) + 8)
	for _, r := range text {
		switch r {
		case '&':
			b.WriteString("&amp;")
		case '<':
			b.WriteString("&lt;")
		case '>':
			b.WriteString("&gt;")
		default:
			b.WriteRune(r)
		}
	}
	return b.String()
}

// EscapeAttr escapes &, <, > and " for a double-quoted attribute value.
func EscapeAttr(text string) string {
	if !strings.ContainsAny(text, "&<>\"") {
		return text
	}
	var b strings.Builder
	b.Grow(len(text) + 8)
	for _, r := range text {
		switch r {
		case '&':
			b.WriteString("&amp;")
		case '<':
			b.WriteString("&lt;")
		case '>':
			b.WriteString("&gt;")
		case '"':
			b.WriteString("&quot;")
		default:
			b.WriteRune(r)
		}
	}
	return b.String()
}
