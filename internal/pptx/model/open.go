package model

import (
	"archive/zip"
	"bytes"
	"errors"
	"fmt"
	"os"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// OpenError is a file that cannot be opened as a deck: not a zip
// package, a package without a readable presentation part, or one that
// trips a safety limit. Error says what is wrong in package terms, for
// a reader of the contract's errors (section 10), without the engine's
// error chain or the file's path; Unwrap returns the cause, so
// errors.Is(err, opc.ErrLimit) still holds.
type OpenError struct {
	msg string
	err error
}

// Error returns what is wrong with the file, in package terms.
func (e *OpenError) Error() string { return e.msg }

// Unwrap returns the cause, or nil.
func (e *OpenError) Unwrap() error { return e.err }

// Open opens the deck file at path: its package and its presentation
// (OpenDeck). Every failure is an *OpenError; the caller closes the
// package.
func Open(path string) (*opc.Package, *Deck, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, nil, packageError(path, err)
	}
	d, err := OpenDeck(p)
	if err != nil {
		p.Close() //nolint:errcheck // the open failed: closing releases the file, and its error adds nothing
		return nil, nil, err
	}
	return p, d, nil
}

// compoundMagic starts every OLE compound file ([MS-CFB] 2.2): a legacy
// binary .ppt, or an encrypted or password-protected deck.
var compoundMagic = []byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}

// packageError words a failure of opc.Open on the file at path.
func packageError(path string, err error) *OpenError {
	switch {
	case errors.Is(err, opc.ErrLimit):
		return &OpenError{"the package exceeds a safety limit: " + limitWhat(err), err}
	case errors.Is(err, zip.ErrFormat):
		if isCompound(path) {
			return &OpenError{"the file is an OLE compound file (a legacy .ppt, or an encrypted or password-protected deck), not a zip package", err}
		}
		return &OpenError{"the file is not a zip package", err}
	case errors.Is(err, zip.ErrAlgorithm):
		return &OpenError{"the package uses a zip compression method other than stored or deflated", err}
	}
	return &OpenError{"the file cannot be opened as a zip package", err}
}

// isCompound reports whether the file at path starts with the OLE
// compound file signature.
func isCompound(path string) bool {
	f, err := os.Open(path) //nolint:gosec // G304: the deck is the file the caller named
	if err != nil {
		return false
	}
	defer f.Close() //nolint:errcheck // read only
	head := make([]byte, len(compoundMagic))
	n, err := f.ReadAt(head, 0)
	return err == nil && n == len(head) && bytes.Equal(head, compoundMagic)
}

// limitWhat returns which safety limit err reports tripping and by how
// much: the text after opc.ErrLimit's own.
func limitWhat(err error) string {
	s := err.Error()
	if _, what, ok := strings.Cut(s, opc.ErrLimit.Error()+": "); ok {
		return what
	}
	return "a size, ratio or entry count"
}

// partError words a failure to read the part called name (with or
// without its leading slash): it names the part as read shows parts and
// says what is wrong with it.
func partError(name string, err error) *OpenError {
	name = strings.TrimPrefix(name, "/")
	var se *tree.SyntaxError
	switch {
	case errors.As(err, &se):
		return &OpenError{fmt.Sprintf("%s is not well-formed XML (line %d: %s)", name, se.Line, se.Msg), err}
	case errors.Is(err, opc.ErrLimit):
		return &OpenError{name + " exceeds a safety limit: " + limitWhat(err), err}
	case errors.Is(err, opc.ErrNoPart):
		return &OpenError{name + " is not in the package", err}
	}
	return &OpenError{name + " cannot be read: its zip member is damaged", err}
}

// presentation locates the package's presentation part (the target of
// its first internal officeDocument relationship) and parses it. A
// package without one, whose relationship names no part, or whose part
// cannot be read or has another root is an *OpenError saying so.
func presentation(p *opc.Package) (string, *tree.Document, error) {
	rels, err := p.Rels("/")
	if err != nil {
		return "", nil, partError(opc.RelsName("/"), err)
	}
	var name string
	for _, r := range rels.All() {
		if relType(r.Type, ctypes.RelOfficeDocument) && !r.External() {
			if name, err = rels.TargetPart(r); err != nil {
				return "", nil, &OpenError{"the package has no presentation part: its relationship " + r.ID + " names no part", err}
			}
			break
		}
	}
	if name == "" {
		return "", nil, &OpenError{"the package has no presentation part", nil}
	}
	if !p.Has(name) {
		return "", nil, &OpenError{"the package has no presentation part: its relationship names " + strings.TrimPrefix(name, "/") + ", which is not in the package", nil}
	}
	pt, err := p.Part(name)
	if err != nil {
		return "", nil, partError(name, err)
	}
	doc, err := pt.Tree()
	if err != nil {
		return "", nil, partError(name, err)
	}
	if !derive.Is(doc.Root(), derive.PML, "presentation") {
		return "", nil, &OpenError{strings.TrimPrefix(name, "/") + " has no presentation root", nil}
	}
	return name, doc, nil
}
