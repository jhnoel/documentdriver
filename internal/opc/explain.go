package opc

import (
	"archive/zip"
	"bytes"
	"errors"
	"fmt"
	"io"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"io/fs"
	"os"
)

// OpenError is a file that cannot be opened as a zip package at all.
// Error keeps the Go form ("opc: <name>: <cause>"); Explain says what is
// wrong in words for a reader of the contract's errors.
type OpenError struct {
	// Name labels the package: the path the caller gave, or "(in
	// memory)".
	Name string
	// Compound is set when the file is an OLE compound file: a legacy
	// binary Office file, or an encrypted or password-protected one.
	Compound bool
	// Err is the zip reader's error.
	Err error
}

// Error returns the error with its package prefix and name.
func (e *OpenError) Error() string { return "opc: " + e.Name + ": " + e.Err.Error() }

// Unwrap returns the zip reader's error.
func (e *OpenError) Unwrap() error { return e.Err }

// Explain says what is wrong with the file, without a package prefix
// or a path: the one wording of the four tools (rule R7).
func (e *OpenError) Explain() string {
	switch {
	case e.Compound:
		return "the file is not a zip package but an OLE compound file: a legacy binary Office file, or an encrypted or password-protected one"
	case errors.Is(e.Err, zip.ErrFormat):
		return "the file is not a zip package"
	case errors.Is(e.Err, zip.ErrAlgorithm):
		return "the package uses a zip compression method other than stored or deflated"
	}
	return "the file cannot be opened as a zip package"
}

// compoundMagic starts every OLE compound file ([MS-CFB] 2.2).
var compoundMagic = []byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}

// isCompound reports whether r starts with the OLE compound file
// signature.
func isCompound(r io.ReaderAt) bool {
	head := make([]byte, len(compoundMagic))
	n, err := r.ReadAt(head, 0)
	return n == len(head) && (err == nil || err == io.EOF) && bytes.Equal(head, compoundMagic)
}

// LimitError is a safety limit tripping (it matches ErrLimit with
// errors.Is). Error keeps the Go form; Explain says which limit, for a
// reader of the contract's errors.
type LimitError struct {
	// What says which limit tripped and by how much.
	What string
}

// limitf returns a LimitError whose What is formatted from format and
// args.
func limitf(format string, args ...any) *LimitError {
	return &LimitError{What: fmt.Sprintf(format, args...)}
}

// Error returns ErrLimit's text and which limit tripped.
func (e *LimitError) Error() string { return ErrLimit.Error() + ": " + e.What }

// Is reports whether target is ErrLimit.
func (e *LimitError) Is(target error) bool { return target == ErrLimit }

// Explain says which limit tripped, without a package prefix.
func (e *LimitError) Explain() string { return "the package exceeds a safety limit: " + e.What }

// PartError is a part that cannot be read: its zip member cannot be
// decompressed, reading it trips a safety limit (Err is a *LimitError),
// or its XML is not well formed (Err is a *tree.SyntaxError). Error
// keeps the Go form ("opc: <part>: <cause>"); Explain says what is wrong
// in words for a reader of the contract's errors.
type PartError struct {
	// Name is the part name, with its leading slash.
	Name string
	// Err is the cause.
	Err error
}

// Error returns the error with its package prefix and part name.
func (e *PartError) Error() string { return "opc: " + e.Name + ": " + e.Err.Error() }

// Unwrap returns the cause.
func (e *PartError) Unwrap() error { return e.Err }

// Explain says what is wrong with the part, naming it as read shows
// parts (no leading slash), without a package prefix or a byte offset.
func (e *PartError) Explain() string {
	name := strings.TrimPrefix(e.Name, "/")
	if se, ok := errors.AsType[*tree.SyntaxError](e.Err); ok {
		return fmt.Sprintf("%s is not well-formed XML (line %d: %s)", name, se.Line, se.Msg)
	}
	if le, ok := errors.AsType[*LimitError](e.Err); ok {
		return name + " cannot be read: " + le.Explain()
	}
	return name + " cannot be read: its zip member is damaged"
}

// MainPartError is a package without a usable main part (the target of
// its officeDocument relationship, or Visio's document relationship):
// no relationship names one, several do, the part it names is not in
// the package,
// the part cannot be read or is not well formed, or its root is another
// element. All four tools give it as invalid_document (rule R7); Explain
// is its one wording.
type MainPartError struct {
	// Kind names the main part in words: "document", "presentation",
	// "workbook", "Visio document", or MainDocument when no format is
	// named.
	Kind string
	// Name is the part name the relationship names, with its leading
	// slash (the first one's, with Several); "" when no relationship
	// names a part.
	Name string
	// Root, when set, is the local name of the root element the part
	// should have and does not.
	Root string
	// Err is the cause: ErrNoPart for a part not in the package, a
	// *PartError for one that cannot be read, the relationship's error
	// when it names no part (Name is then ""); nil otherwise.
	Err error
	// Several, when above 1, is how many main relationships of type Rel
	// the package has, though it may have one (ruling C-batch3-8): no
	// one of them is the main part.
	Several int
	// Rel names the main relationship's type in words, the last segment
	// of its type ("officeDocument", "document"); used with Several.
	Rel string
	// States says which other kind of document the package states its
	// main part is (StatesOther), or "": why the part asked for is not
	// there.
	States string
}

// Error returns the error with its package prefix.
func (e *MainPartError) Error() string {
	if e.Err != nil {
		return "opc: " + e.Explain() + ": " + e.Err.Error()
	}
	return "opc: " + e.Explain()
}

// Unwrap returns the cause, or nil.
func (e *MainPartError) Unwrap() error { return e.Err }

// ExplainDetail returns States, for cli: the detail of the errors
// object's entry.
func (e *MainPartError) ExplainDetail() string { return e.States }

// Explain says what is wrong with the main part, naming it as read
// shows parts (no leading slash), without a package prefix.
func (e *MainPartError) Explain() string {
	name := strings.TrimPrefix(e.Name, "/")
	none := "the package has no " + e.Kind + " part"
	if pe, ok := errors.AsType[*PartError](e.Err); ok {
		return pe.Explain()
	}
	switch {
	case e.Several > 1:
		return "the package has " + strconv.Itoa(e.Several) + " " + e.Rel + " relationships; it may have one"
	case name == "" && e.Err != nil:
		return none + ": its relationship names no part"
	case name == "" && e.Kind == MainDocument:
		return "the package names no main document"
	case name == "":
		return none
	case e.Root != "":
		return name + " has no " + e.Root + " root"
	case errors.Is(e.Err, ErrNoPart):
		return none + ": its relationship names " + name + ", which is not in the package"
	}
	return none + ": " + name + " cannot be read"
}

// MainTree returns the tree of the package's main part called name (a
// relationship's target, with its leading slash, as MainPart returns it;
// "" when no relationship names one) and checks its root with isRoot. A part that
// is missing, cannot be read, is not well formed or whose root isRoot
// refuses is a *MainPartError of kind, whose root is root.
func (p *Package) MainTree(name, kind, root string, isRoot func(*tree.Node) bool) (*tree.Document, error) {
	if name == "" {
		return nil, &MainPartError{Kind: kind}
	}
	if !p.Has(name) {
		return nil, &MainPartError{Kind: kind, Name: name, Err: ErrNoPart}
	}
	pt, err := p.Part(name)
	if err != nil {
		return nil, &MainPartError{Kind: kind, Name: name, Err: err}
	}
	doc, err := pt.Tree()
	if err != nil {
		return nil, &MainPartError{Kind: kind, Name: name, Err: err}
	}
	if r := doc.Root(); r == nil || !isRoot(r) {
		return nil, p.WrongRoot(kind, name, root)
	}
	return doc, nil
}

// WriteError is a save that could not write its target file: the
// temporary file beside it could not be created, written, synced or
// renamed over it. The file at Path is untouched. Error keeps the Go
// form; Explain names only Path, which the caller gave, and the reason,
// never the temporary file.
type WriteError struct {
	// Path is the file the save was to write.
	Path string
	// Err is the failure, as the file system or a fault hook gave it.
	Err error
}

// Error returns the error with its package prefix, the target and the
// underlying error.
func (e *WriteError) Error() string { return "opc: write " + e.Path + ": " + e.Err.Error() }

// Unwrap returns the underlying error.
func (e *WriteError) Unwrap() error { return e.Err }

// Explain says which file could not be written and why, without a
// package prefix or the temporary file's name.
func (e *WriteError) Explain() string { return "cannot write " + e.Path + ": " + reason(e.Err) }

// reason is err's innermost file system cause (the errno text of a path,
// link or syscall error, which name no file), or err's text when it has
// none.
func reason(err error) string {
	if pe, ok := errors.AsType[*fs.PathError](err); ok {
		return pe.Err.Error()
	}
	if le, ok := errors.AsType[*os.LinkError](err); ok {
		return le.Err.Error()
	}
	if se, ok := errors.AsType[*os.SyscallError](err); ok {
		return se.Err.Error()
	}
	return err.Error()
}
