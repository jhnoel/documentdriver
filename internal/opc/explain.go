package opc

import (
	"bytes"
	"fmt"
	"io"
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
// or a path.
func (e *OpenError) Explain() string {
	if e.Compound {
		return "the file is not a zip package but an OLE compound file: a legacy binary Office file, or an encrypted or password-protected one"
	}
	return "the file is not a zip package"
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
