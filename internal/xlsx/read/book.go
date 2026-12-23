package read

import (
	"errors"
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// Options are what read takes from outside the package.
type Options struct {
	// Limits are the package's safety limits; the zero Limits means
	// opc.DefaultLimits (decision 15). Tests lower them.
	Limits opc.Limits
	// Checkpoint, when set, is called where reading holds the most (a
	// sheet scanned with its output beside it), for the memory test
	// (laws.MeasureMemory).
	Checkpoint func(string)
	// MaxOutput bounds the encoded cells of a read and the matches of a
	// find, in bytes; 0 means DefaultMaxOutput. Tests lower it.
	MaxOutput int
}

// DefaultMaxOutput is the output budget of one read or find: 64 MiB. A
// read past it stops at a row boundary with truncated.next, as --limit
// does; a find stops with truncated.after. A single row whose cells
// alone pass it is refused (operation_failed: read fewer columns).
// --limit counts cells, and a cell can hold up to 32,767 characters, so
// the cell limit alone does not bound memory.
const DefaultMaxOutput = 64 << 20

// maxOutput is opt.MaxOutput or the default.
func (o Options) maxOutput() int {
	if o.MaxOutput > 0 {
		return o.MaxOutput
	}
	return DefaultMaxOutput
}

// mark calls the checkpoint, if any.
func (o Options) mark(name string) {
	if o.Checkpoint != nil {
		o.Checkpoint(name)
	}
}

// DefaultLimit is read's and find's --limit when the flag is absent:
// 10,000 non-empty cells for read (decision 6) and 10,000 matches for
// find (approved).
const DefaultLimit = 10000

// SheetKind is what a <sheet> entry's relationship points at.
type SheetKind uint8

// The sheet kinds. Only a Worksheet has cells to read; the others are
// listed in the summary with a NoteSheetKind note.
const (
	Worksheet SheetKind = iota
	Chartsheet
	Dialogsheet
	Macrosheet
	// MissingSheet is a <sheet> whose relationship is absent, external,
	// of another type, or points at a part the package lacks (a
	// NoteSheet note).
	MissingSheet
)

// SheetInfo is one <sheet> of workbook.xml, in tab order.
type SheetInfo struct {
	// Name is the stored name (sheet@name).
	Name string
	// State is sheet@state as stored: "visible" (also when absent),
	// "hidden" or "veryHidden". The summary prints it through
	// stateName.
	State string
	// Kind is from the relationship type (ctypes.RelWorksheet and the
	// others; compared with ctypes.Is, so Strict types match).
	Kind SheetKind
	// Part is the target part name ("" for MissingSheet).
	Part string
	// Pos is the 0-based position in <sheets>, which a defined name's
	// localSheetId refers to.
	Pos int
}

// DefinedName is one <definedName> of workbook.xml.
type DefinedName struct {
	// Name is definedName@name as stored ("_xlnm.Print_Area" keeps its
	// prefix).
	Name string
	// Local is the sheet position of localSheetId, or -1 for workbook
	// scope. A localSheetId that is not a valid position is -2 (the
	// summary leaves scope out and adds a NoteName note).
	Local int
	// Text is the stored formula (the element's text, not trimmed).
	Text string
	// Hidden is definedName@hidden.
	Hidden bool
}

// Book is an open workbook: the package, the workbook part's facts, and
// the auxiliary parts loaded on first use. A Book is used by one command
// and is not safe for concurrent use.
type Book struct {
	// Base is cli.Hash(input).
	Base string
	// Sheets are the <sheet> entries in tab order; Names the
	// <definedName> entries in document order.
	Sheets []SheetInfo
	Names  []DefinedName
	// Date1904 is workbookPr@date1904 ("1" or "true").
	Date1904 bool
	// FullCalcOnLoad is calcPr@fullCalcOnLoad ("1" or "true"): read's
	// values_stale (decision 7).
	FullCalcOnLoad bool
	// Notes collect the notes of the command using the Book, starting
	// with opc's leniency notes (NotePackage, at "package").
	Notes *model.Notes

	pkg *opc.Package
	// The workbook part and its relationships.
	part string
	rels *opc.Rels
	// Lazily loaded parts; done says the load was tried (a failed load
	// is noted once and stays nil).
	styles     *Styles
	stylesDone bool
	stylesNote partNote
	sst        *sheet.SST
	sstDone    bool
	sstNote    partNote
	meta       *Metadata
	metaDone   bool
	metaNote   partNote
	tables     map[string][]Table // by sheet part
	// fatal is the first opc.ErrLimit trip of a lazy load (Err).
	fatal error
}

// openBook opens input as a workbook: opc.OpenBytes with opt.Limits, the
// workbook part sml.WorkbookPart resolves (its *opc.MainPartError is
// invalid_document, in opc's words), its content type (one of the SpreadsheetML or macro-enabled workbook
// and template main types: ctypes.CTSpreadsheetmlSheetMain,
// CTSpreadsheetmlTemplateMain, CTMsExcelSheetMacroEnabledMain,
// CTMsExcelTemplateMacroEnabledMain; anything else, such as a binary
// workbook, is invalid_document), its tree (the <workbook> root in
// either main namespace), and from it: sheets (with their relationship
// kinds and parts), defined names, workbookPr@date1904 and
// calcPr@fullCalcOnLoad.
//
// Namespaces: elements in either main namespace (Transitional or
// Strict) are read; a sheet's r:id is the attribute in the
// relationships namespace of either flavour
// (http://schemas.openxmlformats.org/officeDocument/2006/relationships
// or http://purl.oclc.org/ooxml/officeDocument/relationships), found by
// namespace, not by the prefix "r". Relationship types are compared with
// ctypes.Is, so Strict types match.
//
// Errors are the invalid_document cases of doc.go. A sheet entry with a
// missing relationship or part is not an error: it is a MissingSheet
// with a NoteSheet note (contract §10). The workbook relationships
// failing to parse is invalid_document (no sheet can be found).
func openBook(input []byte, opt Options) (*Book, error) {
	pkg, err := opc.OpenBytes(input, opt.Limits)
	if err != nil {
		return nil, cannotOpen(err)
	}
	fail := func(msg string, cause error) (*Book, error) {
		pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
		return nil, invalidDocument(msg, cause)
	}

	// A package the workbook cannot be found in is worded by opc, as in
	// the other tools (rule R7).
	failOpen := func(err error) (*Book, error) {
		pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
		return nil, cannotOpen(err)
	}
	wb, err := sml.WorkbookPart(pkg)
	if err != nil {
		return failOpen(err)
	}

	// A content types stream that is missing, not well formed or under
	// another root is a defect apply copies through (contract section
	// 10): the workbook is read with a note, its part's type unchecked.
	var ctNote string
	if err := pkg.RegistersTypes(); err != nil {
		cte, ok := errors.AsType[*opc.ContentTypesError](err)
		if !ok || errors.Is(err, opc.ErrLimit) {
			return fail("the package has no readable content types", err)
		}
		ctNote = cte.Detail() + ": no content type is read from it, and the workbook part's is not checked"
	} else {
		ct, err := pkg.ContentTypes()
		if err != nil {
			return fail("the package has no readable content types", err)
		}
		got, ok := ct.Lookup(wb)
		if !ok {
			return fail("the workbook part has no content type", nil)
		}
		switch got {
		case ctypes.CTSpreadsheetmlSheetMain, ctypes.CTSpreadsheetmlTemplateMain,
			ctypes.CTMsExcelSheetMacroEnabledMain, ctypes.CTMsExcelTemplateMacroEnabledMain:
		default:
			detail := pkg.StatesOther(sml.MainKind)
			pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
			return nil, &cli.Error{Code: cli.CodeInvalidDocument, Message: "the workbook part is not a SpreadsheetML workbook", Detail: detail}
		}
	}

	doc, err := pkg.MainTree(wb, sml.MainKind, "workbook", isWorkbookRoot)
	if err != nil {
		return failOpen(err)
	}
	wroot := doc.Root()
	rels, err := pkg.Rels(wb)
	if err != nil {
		return fail("the workbook relationships cannot be read", err)
	}

	b := &Book{
		Base:  cli.Hash(input),
		Notes: &model.Notes{},
		pkg:   pkg,
		part:  wb,
		rels:  rels,
	}
	for _, n := range pkg.Notes() {
		b.Notes.Add(model.NotePackage, "package", n)
	}
	if ctNote != "" {
		b.Notes.Add(model.NotePackage, opc.ContentTypesName[1:], ctNote)
	}

	ns := wroot.Space()
	if pr := wroot.Child(ns, "workbookPr"); pr != nil {
		if v, ok := pr.Attr("date1904"); ok {
			b.Date1904 = sml.IsTrue(v)
		}
	}
	if cp := wroot.Child(ns, "calcPr"); cp != nil {
		if v, ok := cp.Attr("fullCalcOnLoad"); ok {
			b.FullCalcOnLoad = sml.IsTrue(v)
		}
	}
	b.Sheets = readSheets(wroot.Child(ns, "sheets"), rels, pkg, b.Notes)
	for _, n := range sml.DefinedNames(wroot.Child(ns, "definedNames"), len(b.Sheets)) {
		b.Names = append(b.Names, DefinedName{Name: n.Name, Local: n.Local, Text: n.Text, Hidden: n.Hidden})
	}
	return b, nil
}

// isWorkbookRoot reports whether n is a <workbook> root in a main
// namespace.
func isWorkbookRoot(n *tree.Node) bool {
	return sml.IsMain(n.Space()) && n.Local() == "workbook"
}

// readSheets reads the <sheet> entries of sheetsEl (which may be nil),
// resolving each through sml.SheetEntries and sml.ResolveSheet and
// recording a NoteSheet note for each entry that resolves to a missing
// or non-worksheet part, and for each that an address cannot reach
// because an earlier sheet has its name (as Sheet compares names).
func readSheets(sheetsEl *tree.Node, rels *opc.Rels, pkg *opc.Package, notes *model.Notes) []SheetInfo {
	if sheetsEl == nil {
		return nil
	}
	// One pass over the relationships into a map: opc.Rels.Get walks
	// them all on every call, which made a workbook of n sheets cost
	// O(n^2) to open (AGENTS.md: never scan every relationship in a
	// per-element loop). The first relationship with an id wins, as Get
	// answers.
	byID := sml.RelsByID(rels)
	var out []SheetInfo
	named := map[string]bool{}
	for _, e := range sml.SheetEntries(sheetsEl) {
		info := SheetInfo{Pos: e.Pos, Name: e.Name, State: e.State}
		part, kind, problem := sml.ResolveSheet(e, rels, byID, pkg)
		info.Part = part
		switch kind {
		case sml.KindWorksheet:
			info.Kind = Worksheet
		case sml.KindChartsheet:
			info.Kind = Chartsheet
		case sml.KindDialogsheet:
			info.Kind = Dialogsheet
		case sml.KindMacrosheet:
			info.Kind = Macrosheet
		default:
			info.Kind = MissingSheet
		}
		if problem != "" {
			notes.Add(model.NoteSheet, model.SheetID(info.Name), problem)
		}
		if name := casefold.Simple(info.Name); named[name] {
			notes.Add(model.NoteSheet, model.SheetID(info.Name), "an earlier sheet has the same name: addresses with it mean the first one")
		} else {
			named[name] = true
		}
		out = append(out, info)
	}
	return out
}

// partNote is the NotePart note of a lazy load that failed: the part,
// why, and whether Notes has it. A Book that serves several reads
// (BookReader) gives it in each read that asks for the part.
type partNote struct {
	part, why string
	told      bool
}

// tell adds the note to b.Notes, once until told is cleared; it does
// nothing for a load that did not fail.
func (n *partNote) tell(b *Book) {
	if n.why != "" && !n.told {
		n.told = true
		b.Notes.Add(model.NotePart, n.part, n.why)
	}
}

// recordLimit records the first opc.ErrLimit trip of a lazy load, for
// Err.
func (b *Book) recordLimit(err error) {
	if b.fatal == nil && errors.Is(err, opc.ErrLimit) {
		b.fatal = err
	}
}

// target is the target part name of the first internal relationship of
// the given type from the workbook's relationships, or "" when there is
// none or its part is missing.
func (b *Book) target(rel string) string {
	for _, r := range b.rels.All() {
		if !ctypes.Is(r.Type, rel) || r.External() {
			continue
		}
		p, err := b.rels.TargetPart(r)
		if err != nil || !b.pkg.Has(p) {
			continue
		}
		return p
	}
	return ""
}

// Err is the invalid_document error of the first safety-limit trip
// (errors.Is(err, opc.ErrLimit)) of any part the Book read lazily
// (SheetText, SST, Styles, Metadata, Tables), or nil. A loader that trips
// a limit records it here and returns what it would for an unreadable
// part; every command checks Err before returning its result, and
// returns Err instead (contract §10: a limit trip is invalid_document).
func (b *Book) Err() error {
	return b.fatal
}

// Close releases the package.
func (b *Book) Close() {
	if b.pkg != nil {
		b.pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	}
}

// Sheet finds a sheet by name, ignoring case as Excel does
// (strings.EqualFold); ok is false when there is none.
func (b *Book) Sheet(name string) (*SheetInfo, bool) {
	for i := range b.Sheets {
		if strings.EqualFold(b.Sheets[i].Name, name) {
			return &b.Sheets[i], true
		}
	}
	return nil, false
}

// SheetText returns a worksheet part's text (opc.Part.OriginalString,
// no copy). The error, for a missing or undecompressable part, makes the
// sheet unreadable; a limit trip is also recorded for Err.
func (b *Book) SheetText(sh *SheetInfo) (string, error) {
	pt, err := b.pkg.Part(sh.Part)
	if err != nil {
		return "", err
	}
	s, ok, err := pt.OriginalString()
	if err != nil {
		b.recordLimit(err)
		return "", err
	}
	if !ok {
		return "", fmt.Errorf("sheet: part %s has no stored bytes", sh.Part)
	}
	return s, nil
}

// Forget drops a sheet part's cached text after the caller is done with
// it (opc.Part.Forget), so the summary and find hold one sheet at a time.
func (b *Book) Forget(sh *SheetInfo) {
	if sh == nil || sh.Part == "" {
		return
	}
	pt, err := b.pkg.Part(sh.Part)
	if err != nil {
		return
	}
	pt.Forget()
}

// SST returns the shared strings, indexed on first use (the workbook's
// RelSharedStrings target, sheet.OpenSST of its text). It is nil when
// the workbook has none, or when the part is unreadable (a NotePart note
// at the part name, once). The part's text is held while the Book is.
func (b *Book) SST() *sheet.SST {
	if b.sstDone {
		b.sstNote.tell(b)
		return b.sst
	}
	b.sstDone = true
	part := b.target(ctypes.RelSharedStrings)
	if part == "" {
		return nil
	}
	pt, err := b.pkg.Part(part)
	if err != nil {
		b.sstNote = partNote{part: part, why: "the shared strings part is missing"}
		b.sstNote.tell(b)
		return nil
	}
	s, ok, err := pt.OriginalString()
	if err != nil {
		b.recordLimit(err)
		b.sstNote = partNote{part: part, why: "the shared strings part cannot be read"}
		b.sstNote.tell(b)
		return nil
	}
	if !ok {
		b.sstNote = partNote{part: part, why: "the shared strings part has no stored bytes"}
		b.sstNote.tell(b)
		return nil
	}
	sst, err := sheet.OpenSST(s)
	if err != nil {
		b.sstNote = partNote{part: part, why: "the shared strings part cannot be read"}
		b.sstNote.tell(b)
		return nil
	}
	b.sst = sst
	return sst
}

// sheetOf is the sheet the scope of name n refers to ("" for workbook
// scope or an invalid localSheetId).
func (b *Book) sheetOf(n DefinedName) string {
	if n.Local < 0 || n.Local >= len(b.Sheets) {
		return ""
	}
	return model.SheetID(b.Sheets[n.Local].Name)
}

// stateName is the summary's state value: cli.Snake of the stored state
// ("visible", "hidden", "very_hidden"); an unknown stored value is shown
// through cli.Snake too (approved).
func stateName(stored string) string {
	return cli.Snake(stored)
}
