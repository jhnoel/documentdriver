package sml

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// MainPartError is why a package has no one workbook part
// (WorkbookPart). Message says what is wrong in package terms, with no
// package prefix, in the words the other tools use for the same case
// where they have one (opc.MainPartError's, rule R7); every xlsx entry
// point reports it as invalid_document with Message as the message (and
// Cause, when set, as the detail).
type MainPartError struct {
	Message string
	Cause   error
	// Missing is the target part the package lacks ("/xl/workbook.xml"),
	// or "" when the failure is another one.
	Missing string
}

// Error returns Message, followed by the cause when there is one.
func (e *MainPartError) Error() string {
	if e.Cause == nil {
		return e.Message
	}
	return e.Message + ": " + e.Cause.Error()
}

// Explain returns Message, for cli.Explain.
func (e *MainPartError) Explain() string { return e.Message }

// Unwrap returns the cause.
func (e *MainPartError) Unwrap() error { return e.Cause }

// WorkbookPart returns the workbook part's name: the target of the
// package's one internal officeDocument relationship (Transitional or
// Strict type), which the package must have. It is the one resolver of
// the main part for read, find, apply, recalc and the integrity check
// (ruling R7). Package relationships that cannot be read are opc's
// error, as the other tools give it. A *MainPartError when a target
// cannot be resolved, there is no such relationship or there are
// several ("the package has 2 officeDocument relationships; it may have
// one": which one is the main part cannot be derived), or the target
// is not in the package; the first and the last are worded as
// opc.MainPartError words them for every tool ("the package has no
// workbook part", "the package has no workbook part: its relationship
// names xl/workbook.xml, which is not in the package"). An external
// officeDocument relationship names no part and is not counted. Part
// names compare without ASCII case (opc.PartKey), so a target differing
// from the part's name only in case names that part.
func WorkbookPart(pkg *opc.Package) (string, error) {
	rels, err := pkg.Rels("/")
	if err != nil {
		return "", err
	}
	var targets []string
	for _, r := range rels.All() {
		if !ctypes.Is(r.Type, ctypes.RelOfficeDocument) || r.External() {
			continue
		}
		p, err := rels.TargetPart(r)
		if err != nil {
			return "", &MainPartError{Message: (&opc.MainPartError{Kind: "workbook", Err: err}).Explain(), Cause: err}
		}
		targets = append(targets, p)
	}
	switch {
	case len(targets) == 0:
		return "", &MainPartError{Message: (&opc.MainPartError{Kind: "workbook"}).Explain()}
	case len(targets) > 1:
		return "", &MainPartError{Message: "the package has " + strconv.Itoa(len(targets)) + " officeDocument relationships; it may have one"}
	case !pkg.Has(targets[0]):
		return "", &MainPartError{Message: (&opc.MainPartError{Kind: "workbook", Name: targets[0], Err: opc.ErrNoPart}).Explain(), Missing: targets[0]}
	}
	return targets[0], nil
}
