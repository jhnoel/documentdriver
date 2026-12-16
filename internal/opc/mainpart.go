package opc

import (
	"errors"
	"io/fs"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// MainDocument is the kind word of a main part whose format is not
// named: MainPartError then says the package names no main document.
const MainDocument = "main document"

// MainPart returns the name of the package's one main part: the target
// of its one internal package relationship of a type in relTypes
// (ctypes.RelOfficeDocument, Transitional or Strict, or Visio's
// ctypes.RelDocument), which the package must hold. It is the one
// resolver of the main part (rule R7, rulings B67 and C-batch3-8), for
// the four tools and for Recognise, so recognising a file and opening it
// cannot disagree about which part is the main one. kind names the part
// in words ("document", "presentation", "workbook", "Visio document", or
// MainDocument). Package relationships that cannot be read are Rels'
// error; none or several main relationships, a target that names no part
// and one the package does not hold are a *MainPartError of kind. An
// external relationship names no part and is not counted. Part names
// compare without ASCII case (PartKey); the name returned is the one the
// relationship gives.
func (p *Package) MainPart(kind string, relTypes ...string) (string, error) {
	rels, err := p.Rels("/")
	if err != nil {
		return "", err
	}
	return p.MainPartOf(kind, rels.All(), relTypes...)
}

// MainPartOf is MainPart over package relationships the caller read
// itself: docx reads a relationships part in UTF-16, which Rels does not.
func (p *Package) MainPartOf(kind string, rels []Relationship, relTypes ...string) (string, error) {
	var first Relationship
	count := 0
	for _, r := range rels {
		if r.External() || !slices.ContainsFunc(relTypes, func(want string) bool { return ctypes.Is(r.Type, want) }) {
			continue
		}
		if count++; count == 1 {
			first = r
		}
	}
	if count == 0 {
		return "", p.disagreement(&MainPartError{Kind: kind})
	}
	name, err := (&Rels{source: "/"}).TargetPart(first)
	if err == nil && name == "/" {
		err = errors.New("opc: relationship " + first.ID + " names no part")
	}
	if err != nil {
		return "", &MainPartError{Kind: kind, Err: err}
	}
	if count > 1 {
		word := ctypes.Last(first.Type)
		if kind == MainDocument {
			word = "main-document"
		}
		return "", &MainPartError{Kind: kind, Name: name, Several: count, Rel: word}
	}
	if !p.Has(name) {
		return "", &MainPartError{Kind: kind, Name: name, Err: ErrNoPart}
	}
	return name, nil
}

// stated is what a main part is, for a reader: its kind word in
// MainPartError, and the phrase StatesOther gives.
type stated struct{ kind, phrase string }

// statedForms gives the words for each format of ctypes.FormatOf.
func statedForms(format string) (stated, bool) {
	switch format {
	case "docx":
		return stated{"document", "a word-processing document (docx)"}, true
	case "pptx":
		return stated{"presentation", "a presentation (pptx)"}, true
	case "xlsx":
		return stated{"workbook", "a spreadsheet workbook (xlsx)"}, true
	case "vsdx":
		return stated{"Visio document", "a Visio drawing (vsdx)"}, true
	}
	return stated{}, false
}

// StatesOther says, in one clause, which other kind of document the
// package states its main part is, when the tool asked for a main part
// of kind: "the package states its main part is a spreadsheet workbook
// (xlsx)". It is "" when the package states kind, or no format the
// generated table knows. It explains a refusal; it never changes one.
func (p *Package) StatesOther(kind string) string {
	format, err := p.format("")
	if err != nil {
		return ""
	}
	if s, ok := statedForms(format); ok && s.kind != kind {
		return "the package states its main part is " + s.phrase
	}
	return ""
}

// disagreement returns e with what the package states its main part is
// instead, when that is another kind than e's (StatesOther).
func (p *Package) disagreement(e *MainPartError) *MainPartError {
	if e.Kind != MainDocument {
		e.States = p.StatesOther(e.Kind)
	}
	return e
}

// WrongRoot is the error for the main part called name, of kind, whose
// root element is not root, with what the package states the part is
// instead (StatesOther).
func (p *Package) WrongRoot(kind, name, root string) *MainPartError {
	return p.disagreement(&MainPartError{Kind: kind, Name: name, Root: root})
}

// UnrecognisedError is a usable package whose format cannot be stated
// (Recognise): its main part has no readable content type, or one that
// is not in the generated table. The remedy is to name the format.
type UnrecognisedError struct {
	// Path is the file, as the caller gave it.
	Path string
	// Why says what is missing or not known.
	Why string
}

// Error returns the error with its package prefix.
func (e *UnrecognisedError) Error() string { return "opc: " + e.Explain() }

// Explain says which file's format is not recognised, why, and what to
// do, without a package prefix.
func (e *UnrecognisedError) Explain() string {
	return "cannot recognise the format of " + e.Path + ": " + e.Why + "; name the format"
}

// Recognise returns the format ("docx", "pptx", "xlsx" or "vsdx") of the
// file at path, from what the package states about itself and nothing
// else: the content type of its one main part (MainPart), looked up in
// the table generated from Office-authored files (ctypes.FormatOf). It
// never looks at the file's extension, at part names or at a part's
// content, and has no fallback. It reads the zip directory and two small
// parts, under DefaultLimits. A file that is not a package, trips a
// limit or names no one main part is the error every tool gives for it;
// a package whose main content type cannot be stated is an
// *UnrecognisedError; a file that cannot be read is the file system's
// error.
func Recognise(path string) (string, error) {
	p, err := Open(path)
	if err != nil {
		if pe, ok := errors.AsType[*fs.PathError](err); ok {
			return "", pe
		}
		return "", err
	}
	format, err := p.format(path)
	if cerr := p.Close(); err == nil && cerr != nil {
		return "", cerr
	}
	return format, err
}

// maxShownType is how many bytes of a content type a message shows.
const maxShownType = 200

// format is Recognise of the open package, which path names.
func (p *Package) format(path string) (string, error) {
	main, err := p.MainPart(MainDocument, ctypes.RelOfficeDocument, ctypes.RelDocument)
	if err != nil {
		return "", err
	}
	unrecognised := func(why string) (string, error) { return "", &UnrecognisedError{Path: path, Why: why} }
	if err := p.RegistersTypes(); err != nil {
		cte, ok := errors.AsType[*ContentTypesError](err)
		if !ok || errors.Is(err, ErrLimit) {
			return "", err
		}
		return unrecognised(cte.Detail())
	}
	ct, err := p.ContentTypes()
	if err != nil {
		return "", err
	}
	typ, _ := ct.Lookup(main)
	if typ == "" {
		return unrecognised("the content types stream [Content_Types].xml gives the main part " + strings.TrimPrefix(main, "/") + " no type")
	}
	format, ok := ctypes.FormatOf(typ)
	if !ok {
		if len(typ) > maxShownType {
			cut := maxShownType
			for !utf8.RuneStart(typ[cut]) {
				cut--
			}
			typ = typ[:cut] + "..."
		}
		return unrecognised("the main part's content type is `" + typ + "`, which is not one this tool knows")
	}
	return format, nil
}
