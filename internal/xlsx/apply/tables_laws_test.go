package apply

import (
	"bytes"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// The table laws. A table is added and deleted as a part of its own
// with the sheet's relationship, the content types' override and the
// sheet's tableParts, so the format-neutral harness (laws.Suite), whose
// inverse and untargeted laws allow one changed part, does not model
// it; checkTableLaws runs the same five laws with the table's own
// untargeted rule (tableUntouched):
//
//   - identity: every table read shows, sent back as table.add, in one
//     plan, writes nothing (bytes and mtime);
//   - inverse: a table deleted reads back absent and, added back with its
//     name, range, header row and style, reads back as it was; a table
//     added at a free slot reads back with its name and range;
//   - untargeted: each of those writes changes only what tableUntouched
//     allows;
//   - atomicity: a plan failing at each op, and at each save stage, leaves
//     the file as it was; a fault after the rename is not reported;
//   - sequencing: an add and the delete of it write nothing, and [a, b]
//     equals [a] then [b], part for part.

// lawTable is one table of a workbook as the laws need it.
type lawTable struct {
	entry      read.TableEntry
	header     bool
	style      string
	sheetPart  string
	tablePart  string
	sendBack   *ops.TableAdd
	deleteSpec *ops.TableDelete
}

// lawTables returns the tables of the workbook at path, in read's order.
func lawTables(path string) ([]lawTable, error) {
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		return nil, err
	}
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		return nil, err
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil, err
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		return nil, err
	}
	refs := map[string]edit.TableRef{}
	parts := map[string]string{}
	for _, r := range w.Sheets() {
		if r.Kind != edit.KindWorksheet || r.Part == "" {
			continue
		}
		ts, err := w.Tables(r.Name)
		if err != nil {
			continue
		}
		for _, t := range ts {
			refs[strings.ToLower(t.Name)] = t
			parts[strings.ToLower(t.Name)] = r.Part
		}
	}
	var out []lawTable
	for _, e := range wb.Tables {
		ref, ok := refs[strings.ToLower(e.Name)]
		if !ok {
			continue
		}
		style := ""
		if doc, err := w.SmallTree(ref.Part); err == nil && doc.Root() != nil {
			if si := doc.Root().Child(doc.Root().Space(), "tableStyleInfo"); si != nil {
				style, _ = si.Attr("name")
			}
		}
		lt := lawTable{entry: e, header: ref.HeaderRows == 1, style: style, sheetPart: parts[strings.ToLower(e.Name)], tablePart: ref.Part,
			sendBack:   &ops.TableAdd{At: ops.AtRange(e.Ref), Name: e.Name, Header: ops.Ptr(ref.HeaderRows == 1)},
			deleteSpec: &ops.TableDelete{At: ops.AtTable(model.TableID(e.Name))}}
		out = append(out, lt)
	}
	return out, nil
}

// lawSnapshot is a file's bytes and mtime.
type lawSnapshot struct {
	data []byte
	mod  time.Time
}

// snap reads path's snapshot.
func snap(t *testing.T, path string) lawSnapshot {
	t.Helper()
	data, err := os.ReadFile(path) //nolint:gosec // test file
	if err != nil {
		t.Fatal(err)
	}
	st, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	return lawSnapshot{data, st.ModTime()}
}

// same reports how path differs from s ("" when it does not).
func (s lawSnapshot) same(t *testing.T, path string) string {
	t.Helper()
	now := snap(t, path)
	switch {
	case !bytes.Equal(now.data, s.data):
		return "the bytes changed"
	case !now.mod.Equal(s.mod):
		return "the mtime changed"
	}
	return ""
}

// tableReport counts what checkTableLaws exercised.
type tableReport struct {
	Targets, Identity, DeletedBack, DeleteRefused, Added, AddRefused, Pairs, Sequence, Atomic int
	// StyleGap counts tables added back without their style, which
	// only the deleted table named.
	StyleGap int
	// Renamed counts tables without a header row added back with
	// generated column names other than theirs.
	Renamed int
}

// String summarizes r.
func (r tableReport) String() string {
	return fmt.Sprintf("tables %d; identity plans %d; deleted and added back %d (%d refused, %d without their style, %d headerless renamed); added at a slot %d (%d refused); add+delete pairs %d; sequence pairs %d; atomic plans %d",
		r.Targets, r.Identity, r.DeletedBack, r.DeleteRefused, r.StyleGap, r.Renamed, r.Added, r.AddRefused, r.Pairs, r.Sequence, r.Atomic)
}

// tableRefused reports whether err is a documented refusal of a table
// op (operation_failed or unreadable_target).
func tableRefused(err error) bool {
	var e *cli.Error
	return errors.As(err, &e) && (e.Code == cli.CodeOperationFailed || e.Code == cli.CodeUnreadableTarget)
}

// lawRun applies specs to src, writing dst (in place when equal).
func lawRun(src, dst string, specs ...ops.Spec) (*Result, error) {
	opt := Options{}
	if dst != src {
		opt.Out = dst
	}
	return Run(src, ops.NewPlan(specs...), opt)
}

// tableSlot is a free place for a new table: its range and whether its
// first row is a header row.
type tableSlot struct {
	at     string
	header bool
}

// checkTableLaws runs the table laws on the workbook at src: its tables
// (up to budget of them deleted and added back) and the slots, each
// added as a table named Law1, Law2, ...
func checkTableLaws(t *testing.T, src string, slots []tableSlot, budget int, rep *tableReport) {
	t.Helper()
	path := laws.Private(t, src)
	tables, err := lawTables(path)
	if err != nil {
		t.Fatalf("tables: %v", err)
	}
	rep.Targets += len(tables)
	// identity
	if len(tables) > 0 {
		var back []ops.Spec
		for _, lt := range tables {
			back = append(back, lt.sendBack)
		}
		before := snap(t, path)
		if _, err := lawRun(path, path, back...); err != nil {
			t.Errorf("identity plan: %v", err)
		} else if d := before.same(t, path); d != "" {
			t.Errorf("identity plan: %s", d)
		}
		rep.Identity++
	}
	// inverse: delete and add back
	for i, lt := range tables {
		if i >= budget {
			break
		}
		del := filepath.Join(t.TempDir(), "del.xlsx")
		res, err := lawRun(path, del, lt.deleteSpec)
		if err != nil {
			if !tableRefused(err) {
				t.Errorf("%s: delete: %v", lt.entry.Name, err)
			}
			rep.DeleteRefused++
			continue
		}
		after, err := lawTables(del)
		if err != nil {
			t.Fatal(err)
		}
		if slices.ContainsFunc(after, func(o lawTable) bool { return strings.EqualFold(o.entry.Name, lt.entry.Name) }) {
			t.Errorf("%s: a deleted table reads back", lt.entry.Name)
		}
		tableUntouched(t, path, del, lt.sheetPart, lt.tablePart, res.Parts)
		add := *lt.sendBack
		if lt.style != "" {
			add.Style = ops.Ptr(lt.style)
		}
		back := filepath.Join(t.TempDir(), "back.xlsx")
		res, err = lawRun(del, back, &add)
		var e *cli.Error
		if errors.As(err, &e) && e.Path == "ops[0].style" {
			// The style was named only by the deleted table: the tool
			// holds no list of the built-in styles (an open gap), so the
			// table comes back with the workbook's default style.
			add.Style = nil
			res, err = lawRun(del, back, &add)
			rep.StyleGap++
		}
		if err != nil {
			t.Errorf("%s: add back: %v", lt.entry.Name, err)
			continue
		}
		got, err := lawTables(back)
		if err != nil {
			t.Fatal(err)
		}
		i := slices.IndexFunc(got, func(o lawTable) bool { return strings.EqualFold(o.entry.Name, lt.entry.Name) })
		if i >= 0 && !lt.header && !slices.Equal(got[i].entry.Columns, lt.entry.Columns) {
			// A table without a header row comes back with its columns
			// named Column1..n (table.add takes no column names): Excel
			// in another language names them so too (Spalte1, ...).
			got[i].entry.Columns = lt.entry.Columns
			rep.Renamed++
		}
		if i < 0 || !tableSame(got[i], lt, add.Style != nil) {
			t.Errorf("%s: added back reads %+v, was %+v", lt.entry.Name, got, lt.entry)
			continue
		}
		tableUntouched(t, del, back, lt.sheetPart, got[i].tablePart, res.Parts)
		rep.DeletedBack++
	}
	// inverse at the slots, the add+delete pairs, and what the
	// atomicity and sequencing laws apply.
	var accepted []ops.Spec
	for k, sl := range slots {
		name := fmt.Sprintf("Law%d", k+1)
		add := &ops.TableAdd{At: ops.AtRange(sl.at), Name: name, Header: ops.Ptr(sl.header)}
		out := filepath.Join(t.TempDir(), "add.xlsx")
		res, err := lawRun(path, out, add)
		if err != nil {
			if !tableRefused(err) {
				t.Errorf("%s at %s: %v", name, sl.at, err)
			}
			rep.AddRefused++
			continue
		}
		got, err := lawTables(out)
		if err != nil {
			t.Fatal(err)
		}
		i := slices.IndexFunc(got, func(o lawTable) bool { return o.entry.Name == name })
		if i < 0 || !strings.EqualFold(got[i].entry.Ref, sl.at) || got[i].header != sl.header {
			t.Errorf("%s at %s reads back %+v", name, sl.at, got)
			continue
		}
		if len(res.Changed) != 1 || !strings.Contains(string(res.Changed[0]), `"ref":`+q(got[i].entry.Ref)) {
			t.Errorf("%s: changed %s", name, res.Changed)
		}
		tableUntouched(t, path, out, got[i].sheetPart, got[i].tablePart, res.Parts)
		rep.Added++
		accepted = append(accepted, add)
		before := snap(t, path)
		if _, err := lawRun(path, path, add, &ops.TableDelete{At: ops.AtTable(model.TableID(name))}); err != nil {
			t.Errorf("%s: add then delete: %v", name, err)
		} else if d := before.same(t, path); d != "" {
			t.Errorf("%s: add then delete: %s", name, d)
		}
		rep.Pairs++
	}
	for k := 0; k+1 < len(accepted); k += 2 {
		dir := t.TempDir()
		one, two := filepath.Join(dir, "one.xlsx"), filepath.Join(dir, "two.xlsx")
		_, errAB := lawRun(path, one, accepted[k], accepted[k+1])
		_, errA := lawRun(path, two, accepted[k])
		if errAB != nil || errA != nil {
			if !tableRefused(errAB) || !tableRefused(errA) {
				t.Errorf("sequencing: %v / %v", errAB, errA)
			}
			continue
		}
		if _, err := lawRun(two, two, accepted[k+1]); err != nil {
			t.Errorf("sequencing [b]: %v", err)
			continue
		}
		if err := laws.SameParts(one, two, ""); err != nil {
			t.Errorf("sequencing: [a, b] and [a] then [b]: %v", err)
		}
		rep.Sequence++
	}
	if len(accepted) > 0 {
		tableAtomicity(t, src, accepted[0], rep)
	}
}

// tableSame reports whether a table added back shows as the original:
// read's entry, its header setting and, with style, its style.
func tableSame(a, b lawTable, style bool) bool {
	return a.entry.Name == b.entry.Name && a.entry.Sheet == b.entry.Sheet && a.entry.Ref == b.entry.Ref &&
		slices.Equal(a.entry.Columns, b.entry.Columns) && a.header == b.header && (!style || a.style == b.style)
}

// tableAtomicity fails a plan of add at each op and at each save stage
// on private copies of src: the file stays as it was; a fault after the
// rename is not reported and the file is written.
func tableAtomicity(t *testing.T, src string, add ops.Spec, rep *tableReport) {
	t.Helper()
	fail := &ops.TableAdd{At: ops.AtRange("'dd no such sheet'!A1:B2"), Name: "Fail"}
	for _, plan := range [][]ops.Spec{{fail, add}, {add, fail}} {
		path := laws.Private(t, src)
		before := snap(t, path)
		if _, err := lawRun(path, path, plan...); err == nil {
			t.Error("a failing plan succeeded")
		}
		if d := before.same(t, path); d != "" {
			t.Errorf("a failing plan: %s", d)
		}
		rep.Atomic++
	}
	for _, stage := range []string{opc.StageCreate, opc.StageWrite, opc.StageChmod, opc.StageSync, opc.StageClose, opc.StageRename} {
		for _, nth := range []int{1, 2} {
			path := laws.Private(t, src)
			before := snap(t, path)
			seen := 0
			restore := opc.SetFaultHookFor(path, func(st, _ string) error {
				if st == stage {
					seen++
					if seen == nth {
						return errors.New("injected at " + st)
					}
				}
				return nil
			})
			_, err := lawRun(path, path, add)
			restore()
			if seen < nth {
				continue
			}
			if err == nil {
				t.Errorf("commit succeeded with a fault at %s #%d", stage, nth)
			}
			if d := before.same(t, path); d != "" {
				t.Errorf("fault at %s #%d: %s", stage, nth, d)
			}
			rep.Atomic++
		}
	}
	path := laws.Private(t, src)
	before := snap(t, path)
	restore := opc.SetFaultHookFor(path, func(st, _ string) error {
		if st == opc.StageDirSync {
			return errors.New("injected after the rename")
		}
		return nil
	})
	_, err := lawRun(path, path, add)
	restore()
	if err != nil {
		t.Errorf("commit reported %v after the rename", err)
	}
	if before.same(t, path) == "" {
		t.Error("the plan wrote nothing")
	}
}

// tablePartsRe matches a worksheet's tableParts element; relRe and
// overrideRe a relationship and an override naming a part, filled in
// per table.
var tablePartsRe = regexp.MustCompile(`<([A-Za-z_][\w.-]*:)?tableParts\b[^>]*?(/>|>[\s\S]*?</([A-Za-z_][\w.-]*:)?tableParts>)`)

// tableUntouched checks the untargeted law of a table write from src to
// dst, which changed parts: every part but the sheet, its relationships,
// the content types and the table part is byte for byte the same; the
// sheet differs only in its tableParts, the relationships only in a
// relationship to the table part, the content types only in its
// override; and parts lists exactly what changed.
func tableUntouched(t *testing.T, src, dst, sheetPart, tablePart string, parts []string) {
	t.Helper()
	a, err := os.ReadFile(src) //nolint:gosec // test file
	if err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(dst) //nolint:gosec // test file
	if err != nil {
		t.Fatal(err)
	}
	if zipReadable(a) {
		checkUntouched(t, a, b, parts)
	}
	pa, err := xlsxtest.Parts(a)
	if err != nil {
		return // a corpus file archive/zip cannot read: opc copies it through
	}
	pb, err := xlsxtest.Parts(b)
	if err != nil {
		t.Fatal(err)
	}
	sheet := strings.TrimPrefix(sheetPart, "/")
	rels := strings.TrimPrefix(opc.RelsName(sheetPart), "/")
	table := strings.TrimPrefix(tablePart, "/")
	base := table[strings.LastIndexByte(table, '/')+1:]
	relRe := regexp.MustCompile(`<Relationship\b[^>]*Target="[^"]*/` + regexp.QuoteMeta(base) + `"[^>]*/>`)
	// The table's override, and the sheet relationships part's when
	// the package has no Default for rels and the write made or dropped
	// that part (apache-poi InlineStrings.xlsx lists each rels part).
	overrideRe := regexp.MustCompile(`<Override\b[^>]*PartName="/(` + regexp.QuoteMeta(table) + `|` + regexp.QuoteMeta(rels) + `)"[^>]*/>`)
	for _, name := range slices.Sorted(func(yield func(string) bool) {
		seen := map[string]bool{}
		for n := range pa {
			seen[n] = true
			if !yield(n) {
				return
			}
		}
		for n := range pb {
			if !seen[n] && !yield(n) {
				return
			}
		}
	}) {
		x, y := pa[name], pb[name]
		switch {
		case strings.EqualFold(name, table):
		case strings.EqualFold(name, sheet):
			if tablePartsRe.ReplaceAllString(string(x), "") != tablePartsRe.ReplaceAllString(string(y), "") {
				t.Errorf("%s changed outside its tableParts", name)
			}
		case strings.EqualFold(name, rels):
			if x == nil || y == nil {
				// Created or dropped: what is left besides the table's
				// relationship is no relationship.
				if rest := relRe.ReplaceAllString(string(x)+string(y), ""); strings.Contains(rest, "<Relationship ") {
					t.Errorf("%s holds other relationships: %s", name, rest)
				}
				continue
			}
			if relRe.ReplaceAllString(string(x), "") != relRe.ReplaceAllString(string(y), "") {
				t.Errorf("%s changed beyond the table's relationship", name)
			}
		case name == "[Content_Types].xml":
			if overrideRe.ReplaceAllString(string(x), "") != overrideRe.ReplaceAllString(string(y), "") {
				t.Errorf("%s changed beyond the table's override", name)
			}
		case !bytes.Equal(x, y):
			t.Errorf("untargeted part %s changed", name)
		}
	}
}

// tbLawSlots are the free places of tbBook the laws add tables at.
var tbLawSlots = []tableSlot{{"Data!A1:D4", true}, {"Other!K5:L6", false}, {"Filt!E1:E3", false}, {"Bad!A3:B4", false}}

// TestLawsTables runs the table laws on the table workbook: T1 and T3
// (both read by a formula or a name: their deletes are refused), on the
// workbook without those readers (deleted and added back), and four
// slots added.
func TestLawsTables(t *testing.T) {
	xlsxtest.Skip(t, func() {
		var rep tableReport
		p, err := tbBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		checkTableLaws(t, p, tbLawSlots, 4, &rep)
		free := tbBook()
		free.DefinedNames = `<definedName name="Rate">0.2</definedName>`
		free.Sheets[1].Rows = strings.Replace(free.Sheets[1].Rows, `<c r="D1"><f>SUM(T1[b])</f><v>3</v></c>`, "", 1)
		free.Sheets[1].Tail = `<mergeCells count="1"><mergeCell ref="F1:G2"/></mergeCells>`
		p, err = free.Write(t.TempDir(), "free.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		checkTableLaws(t, p, nil, 4, &rep)
		if rep.Targets != 4 || rep.Identity != 2 || rep.DeleteRefused != 2 || rep.DeletedBack != 2 || rep.Added != 4 || rep.Pairs != 4 || rep.Sequence != 2 || rep.Atomic < 8 || rep.StyleGap != 1 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}
