package integrity

import (
	"cmp"
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/opc"
)

// Kind names a class of fault. Kinds are internal: they map to no hazard
// or contract error wording.
type Kind string

// The kinds, by area.
const (
	// The package.
	PackageUnreadable   Kind = "package.unreadable"
	PackageNoWorkbook   Kind = "package.no-workbook"
	PackageRels         Kind = "package.rels"
	PackageContentTypes Kind = "package.content-types"
	PackageNoType       Kind = "package.no-content-type"
	PackageTypeMismatch Kind = "package.content-type-mismatch"
	PackagePartMissing  Kind = "package.part-missing"
	PackagePartRead     Kind = "package.part-unreadable"
	PackageCalcChain    Kind = "package.calcchain"
	PackageStrict       Kind = "package.strict"
	XMLMalformed        Kind = "xml.malformed"

	// The workbook.
	WorkbookRoot         Kind = "workbook.root"
	WorkbookNoSheets     Kind = "workbook.no-sheets"
	WorkbookNoVisible    Kind = "workbook.no-visible-sheet"
	SheetNameDuplicate   Kind = "sheet.name-duplicate"
	SheetNameInvalid     Kind = "sheet.name-invalid"
	SheetNameHistory     Kind = "sheet.name-history"
	SheetNameApostrophe  Kind = "sheet.name-apostrophe"
	SheetIDDuplicate     Kind = "sheet.id-duplicate"
	SheetRIDDuplicate    Kind = "sheet.rid-duplicate"
	SheetRIDUnresolved   Kind = "sheet.rid-unresolved"
	NameDuplicate        Kind = "name.duplicate"
	NameRefShaped        Kind = "name.ref-shaped"
	NameInvalid          Kind = "name.invalid"
	NameLocalSheet       Kind = "name.local-sheet-range"
	NameEmptyContainer   Kind = "name.empty-container"
	LimitSheetName       Kind = "limits.sheet-name"
	LimitDefinedNameSize Kind = "limits.defined-name"

	// Worksheets.
	WorksheetRoot       Kind = "worksheet.root"
	WorksheetChildOrder Kind = "worksheet.child-order"
	WorksheetChildCount Kind = "worksheet.child-count"
	WorksheetEmpty      Kind = "worksheet.empty-container"
	WorksheetRowOrder   Kind = "worksheet.row-order"
	WorksheetCellOrder  Kind = "worksheet.cell-order"
	WorksheetCellRow    Kind = "worksheet.cell-row"
	WorksheetCellRef    Kind = "worksheet.cell-ref"
	WorksheetCellType   Kind = "worksheet.cell-type"
	WorksheetStyle      Kind = "worksheet.style-range"
	WorksheetDxf        Kind = "worksheet.dxf-range"
	WorksheetSST        Kind = "worksheet.sst-range"
	WorksheetSharedOrph Kind = "worksheet.shared-orphan"
	WorksheetSharedDup  Kind = "worksheet.shared-duplicate-master"
	WorksheetArrayRef   Kind = "worksheet.array-ref"
	WorksheetMergeRef   Kind = "worksheet.merge-ref"
	WorksheetMergeOver  Kind = "worksheet.merge-overlap"
	WorksheetCols       Kind = "worksheet.cols"
	WorksheetDimension  Kind = "worksheet.dimension"
	WorksheetTableRel   Kind = "worksheet.table-rel-unresolved"
	LimitRow            Kind = "limits.row"
	LimitColumn         Kind = "limits.column"
	LimitCellText       Kind = "limits.cell-text"
	LimitFormula        Kind = "limits.formula"

	// Tables.
	TableHeaderMismatch Kind = "table.header-mismatch"
	TableHeaderMissing  Kind = "table.header-missing"
	TableHeaderRows     Kind = "table.header-row-count"
	TableRef            Kind = "table.ref"
	TableColumnCount    Kind = "table.column-count"
	TableColumnDup      Kind = "table.column-name-duplicate"
	TableNameDuplicate  Kind = "table.name-duplicate"
	TableIDDuplicate    Kind = "table.id-duplicate"
	TableFilter         Kind = "table.autofilter-outside"

	// Styles and shared strings.
	StylesMissing   Kind = "styles.missing"
	StylesRange     Kind = "styles.id-range"
	StylesCount     Kind = "styles.count"
	StylesEmpty     Kind = "styles.empty-container"
	SSTUniqueCount  Kind = "sst.unique-count"
	LimitSSTItemLen Kind = "limits.shared-string"
)

// Finding is one error kind in one part: the identity the gate compares.
// Key narrows the kind to what is at fault without saying where (a
// lowercased sheet name, a style index, a header text), so moving a fault
// does not make a new one; it is "" when the kind needs none.
type Finding struct {
	Kind Kind
	// Part is the part name ("/xl/worksheets/sheet1.xml"), "" for the
	// package as a whole.
	Part string
	Key  string
	// From is not part of the identity (Has, Count and the gate ignore
	// it): on a finding GateScoped returns in a copy a plan made
	// (Scope.Copies), the address of the input sheet the copy's markup
	// came from, whose finding it carries ("sheet:Budget"), or its part
	// name when the input lists no sheet for it; "" otherwise.
	From string
}

// compareFindings compares two findings by part, kind and key for sorting.
func compareFindings(a, b Finding) int {
	return cmp.Or(strings.Compare(a.Part, b.Part), strings.Compare(string(a.Kind), string(b.Kind)), strings.Compare(a.Key, b.Key))
}

// String returns the finding's kind, part and key as a readable string.
func (f Finding) String() string {
	s := string(f.Kind)
	if f.Part != "" {
		s += " in " + f.Part
	}
	if f.Key != "" {
		s += " (" + f.Key + ")"
	}
	if f.From != "" {
		s += "; copied from " + f.From + ", which has it in the input"
	}
	return s
}

// Instance is one occurrence of a Finding with where it was found, in the
// words of the workbook ("Sheet1!B7"). The Detail is not part of its
// identity.
type Instance struct {
	Finding
	Detail string
}

// Bounds that keep a hostile package's findings small: instances kept per
// kind and part, and distinct keys per kind and part (more share the
// key "").
const (
	maxInstances = 200
	maxKeys      = 256
)

// Findings counts the findings of one workbook. The zero value is ready.
type Findings struct {
	counts    map[Finding]int
	instances []Instance
	perKind   map[[2]string]int
	keys      map[[2]string]int
	// totals counts the occurrences per kind and part, whatever their key.
	totals map[[2]string]int
	notes  []string
	// sheets maps each worksheet's part key to its sheet name, as the
	// workbook lists it; from maps a copy's part key to what Finding.From
	// says of its findings (labelCopies).
	sheets, from map[string]string
}

// add records one occurrence.
func (f *Findings) add(kind Kind, part, key, detail string) {
	if f.counts == nil {
		f.counts = map[Finding]int{}
		f.perKind = map[[2]string]int{}
		f.keys = map[[2]string]int{}
		f.totals = map[[2]string]int{}
	}
	kp := [2]string{string(kind), part}
	k := Finding{Kind: kind, Part: part, Key: key}
	if _, seen := f.counts[k]; !seen && key != "" {
		if f.keys[kp] >= maxKeys {
			k.Key = ""
		} else {
			f.keys[kp]++
		}
	}
	f.counts[k]++
	f.totals[kp]++
	if f.perKind[kp] < maxInstances {
		f.perKind[kp]++
		f.instances = append(f.instances, Instance{k, detail})
	}
}

// sheet records that the worksheet at part is the sheet name, for
// labelCopies and SheetName; the first name the workbook gives a part is kept.
func (f *Findings) sheet(part, name string) {
	if f.sheets == nil {
		f.sheets = map[string]string{}
	}
	k := opc.PartKey(part)
	if _, ok := f.sheets[k]; !ok {
		f.sheets[k] = name
	}
}

// SheetName returns the name the checked workbook gives the worksheet at
// part (its first, when it lists the part twice), or false when it lists
// no sheet there or its workbook could not be read. A hazard on a
// worksheet's finding is reported at that sheet's address (ruling C12).
func (f *Findings) SheetName(part string) (string, bool) {
	name, ok := f.sheets[opc.PartKey(part)]
	return name, ok
}

// note records a statement about what was not checked, once.
func (f *Findings) note(s string) {
	if !slices.Contains(f.notes, s) {
		f.notes = append(f.notes, s)
	}
}

// Kinds returns the findings, ordered by part, kind, then key, a
// finding in a copy with its From.
func (f *Findings) Kinds() []Finding {
	out := slices.Collect(maps.Keys(f.counts))
	slices.SortFunc(out, compareFindings)
	if len(f.from) > 0 {
		for i := range out {
			out[i].From = f.from[opc.PartKey(out[i].Part)]
		}
	}
	return out
}

// identity returns k without its From, the key its count is kept under.
func identity(k Finding) Finding {
	k.From = ""
	return k
}

// Count returns how often the finding k occurs (k.From is ignored).
func (f *Findings) Count(k Finding) int { return f.counts[identity(k)] }

// Has reports whether the finding k occurs (k.From is ignored).
func (f *Findings) Has(k Finding) bool { return f.Count(k) > 0 }

// HasKind reports whether any finding of the kind occurs.
func (f *Findings) HasKind(k Kind) bool {
	for fi := range f.counts {
		if fi.Kind == k {
			return true
		}
	}
	return false
}

// Len returns the number of distinct findings.
func (f *Findings) Len() int { return len(f.counts) }

// Empty reports whether there are no findings.
func (f *Findings) Empty() bool { return len(f.counts) == 0 }

// Instances returns the occurrences kept (at most 200 per kind and part),
// in the order found.
func (f *Findings) Instances() []Instance { return slices.Clone(f.instances) }

// Notes returns what Check did not check (pending work), in the order
// noted.
func (f *Findings) Notes() []string { return slices.Clone(f.notes) }

// Introduced returns the findings of which after has more occurrences
// than before: new ones, and more of a kind the input already had in that
// part with that key. Faults the input had never count: where before has
// maxKeys keys of a kind in a part, a key it does not name may be one it
// counted without, so such a finding is introduced only when the part has
// more of the kind in all.
func Introduced(before, after *Findings) []Finding {
	var out []Finding
	for _, k := range after.Kinds() {
		if after.Count(k) > before.Count(k) && !before.mayHold(after, k) {
			out = append(out, k)
		}
	}
	return out
}

// mayHold reports whether f may have counted k without its key: f ran out
// of keys for its kind and part, does not name it, and has as many
// occurrences of the kind there as after.
func (f *Findings) mayHold(after *Findings, k Finding) bool {
	kp := [2]string{string(k.Kind), k.Part}
	return f.keys[kp] >= maxKeys && (k.Key == "" || !f.Has(k)) && after.totals[kp] <= f.totals[kp]
}

// GateFailure is a refusal: what the edit would have broken.
type GateFailure struct {
	Introduced []Finding
	// Instances are the occurrences of the introduced findings that
	// were kept, for the message.
	Instances []Instance
}

// Error implements error.
func (g *GateFailure) Error() string {
	var lines []string
	for _, in := range g.Instances {
		l := in.String()
		if in.Detail != "" {
			l += ": " + in.Detail
		}
		lines = append(lines, l)
	}
	if len(lines) == 0 {
		for _, k := range g.Introduced {
			lines = append(lines, k.String())
		}
	}
	const shown = 12
	if more := len(lines) - shown; more > 0 {
		lines = append(lines[:shown], fmt.Sprintf("and %d more", more))
	}
	return "the edit would damage the workbook: " + strings.Join(lines, "; ")
}

// Gate is the commit rule: output may not have a finding input lacks. It
// returns nil or a *GateFailure.
func Gate(input, output []byte) error {
	return GateFindings(Check(input), Check(output))
}

// GateFindings is Gate over two checks already made.
func GateFindings(before, after *Findings) error {
	intro := Introduced(before, after)
	if len(intro) == 0 {
		return nil
	}
	g := &GateFailure{Introduced: intro}
	for _, in := range after.instances {
		if slices.ContainsFunc(intro, func(k Finding) bool { return identity(k) == in.Finding }) {
			g.Instances = append(g.Instances, in)
		}
	}
	return g
}
