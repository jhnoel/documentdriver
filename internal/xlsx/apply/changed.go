package apply

import (
	"bytes"
	"encoding/json"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// finishUnits fills res.Changed from res.Units, read back from data (the
// package as the plan leaves it): a range as {"id", "cells"} with cells
// as read --range shows them in the cells view (at most read.DefaultLimit
// cells; a cut range adds read's "truncated"); a sheet as {"id",
// "formulas_adjusted"}; a name as {"id"} and read --kind names' entry
// fields; a table as {"id"} and read's tables entry fields; with
// res.ChangedIDs beside res.Changed as each unit's id.
// A unit read cannot show (a range on a sheet the plan later
// deleted, a name a later op deleted) is left out. The workbook is read
// once for names and tables and once for the ranges (rangeUnits: one
// scan of each sheet for all its ranges).
func finishUnits(res *Result, data []byte) error {
	res.Changed = make([]json.RawMessage, 0, len(res.Units))
	res.ChangedIDs = make([]string, 0, len(res.Units))
	var wb *read.WorkbookResult
	book := func() (*read.WorkbookResult, error) {
		if wb == nil {
			var err error
			if wb, err = read.Workbook(data, read.Options{}); err != nil {
				return nil, err
			}
		}
		return wb, nil
	}
	ranges, err := rangeUnits(res.Units, data)
	if err != nil {
		return err
	}
	var names map[nameKey]read.NameEntry
	for i, u := range res.Units {
		var v any
		switch u.Kind {
		case ops.UnitRange:
			if ranges[i] != nil {
				res.Changed = append(res.Changed, ranges[i])
				res.ChangedIDs = append(res.ChangedIDs, u.ID)
			}
			continue
		case ops.UnitSheet:
			v = sheetUnit{ID: u.ID, FormulasAdjusted: u.FormulasAdjusted}
		case ops.UnitName:
			if names == nil {
				b, err := book()
				if err != nil {
					return err
				}
				names = nameIndex(b.Names)
			}
			e, ok := findName(names, u.ID)
			if !ok {
				continue
			}
			v = nameUnit{ID: u.ID, NameEntry: e}
		case ops.UnitTable:
			b, err := book()
			if err != nil {
				return err
			}
			i := slices.IndexFunc(b.Tables, func(t read.TableEntry) bool { return strings.EqualFold(model.TableID(t.Name), u.ID) })
			if i < 0 {
				continue
			}
			v = tableUnit{ID: u.ID, TableEntry: b.Tables[i]}
		}
		b, err := cli.Marshal(v)
		if err != nil {
			return err
		}
		res.Changed = append(res.Changed, b)
		res.ChangedIDs = append(res.ChangedIDs, u.ID)
	}
	return nil
}

// rangeUnits returns the rangeUnit JSON of each range in units, read back
// from data, by its index; nil for the other units and for a range read
// cannot show. read.Ranges tokenizes each sheet up to its ranges' last
// row and the units stored after the rows, which --limit counts, and
// lexes the rows between, since the gate has scanned the output in full.
func rangeUnits(units []ops.Unit, data []byte) ([]json.RawMessage, error) {
	var ids []string
	var places []int
	for i, u := range units {
		if u.Kind == ops.UnitRange {
			ids, places = append(ids, u.ID), append(places, i)
		}
	}
	out := make([]json.RawMessage, len(units))
	err := read.Ranges(data, ids, read.RangesRequest{Limit: read.DefaultLimit}, read.Options{}, func(i int, r read.RangeRead, err error) error {
		if err != nil {
			return nil // a range read cannot show is left out
		}
		b, err := cli.Marshal(rangeUnit{ID: ids[i], Cells: r.Cells, Truncated: r.Truncated})
		out[places[i]] = b
		return err
	})
	return out, err
}

type rangeUnit struct {
	ID        string          `json:"id"`
	Cells     *read.CellMap   `json:"cells"`
	Truncated *read.Truncated `json:"truncated,omitempty"`
}

type sheetUnit struct {
	ID               string `json:"id"`
	FormulasAdjusted int    `json:"formulas_adjusted"`
}

type tableUnit struct {
	ID string `json:"id"`
	read.TableEntry
}

type nameUnit struct {
	ID string `json:"id"`
	read.NameEntry
}

// nameKey is a defined name's lookup key: the simple case folds of its
// name and of its scope ("workbook" or a sheet address), equal exactly
// when strings.EqualFold says both are.
type nameKey struct{ name, scope string }

// nameIndex maps the entries of names by nameKey, the first entry of a
// key winning (as a scan in order finds it), so that each changed
// name is one lookup, not a scan of every name.
func nameIndex(names []read.NameEntry) map[nameKey]read.NameEntry {
	m := make(map[nameKey]read.NameEntry, len(names))
	for _, n := range names {
		k := nameKey{casefold.Simple(n.Name), casefold.Simple(n.Scope)}
		if _, dup := m[k]; !dup {
			m[k] = n
		}
	}
	return m
}

// findName finds the entry of name address id ("name:Tax" for workbook
// scope, "name:Budget!Local" for sheet scope; names match ignoring
// case) in names (nameIndex). The id is parsed with model.ParseRef,
// which splits at the last "!" outside quotes, so a sheet name holding
// a quoted "!" is read back as written.
func findName(names map[nameKey]read.NameEntry, id string) (read.NameEntry, bool) {
	ref, err := model.ParseRef(id)
	if err != nil || ref.Kind != model.RefName {
		return read.NameEntry{}, false
	}
	scope := "workbook"
	if ref.Sheet != "" {
		scope = model.SheetID(ref.Sheet)
	}
	n, ok := names[nameKey{casefold.Simple(ref.Name), casefold.Simple(scope)}]
	return n, ok
}

// dropUnread removes from res.Changed (and res.ChangedIDs) every table
// and name the plan deleted and made again (remade, outputLacks's keys)
// that read shows in input exactly as the output shows it (R1: changed
// lists what the input lacked or reads differently). The input's
// summary is read only when changed holds such a unit.
func dropUnread(res *Result, input []byte, remade map[string]bool) error {
	key := func(id string) (model.Ref, bool) {
		ref, err := model.ParseRef(id)
		if err != nil || ref.Kind != model.RefTable && ref.Kind != model.RefName {
			return ref, false
		}
		return ref, remade[unitKey(ref.Kind, ref.Sheet, ref.Name)]
	}
	if !slices.ContainsFunc(res.ChangedIDs, func(id string) bool { _, ok := key(id); return ok }) {
		return nil
	}
	wb, err := read.Workbook(input, read.Options{})
	if err != nil {
		return err
	}
	names := nameIndex(wb.Names)
	keep := 0
	for i, id := range res.ChangedIDs {
		var was any
		if ref, ok := key(id); ok {
			if ref.Kind == model.RefTable {
				if j := slices.IndexFunc(wb.Tables, func(t read.TableEntry) bool { return strings.EqualFold(model.TableID(t.Name), id) }); j >= 0 {
					was = tableUnit{ID: id, TableEntry: wb.Tables[j]}
				}
			} else if e, ok := findName(names, id); ok {
				was = nameUnit{ID: id, NameEntry: e}
			}
		}
		if was != nil {
			b, err := cli.Marshal(was)
			if err != nil {
				return err
			}
			if bytes.Equal(b, res.Changed[i]) {
				continue
			}
		}
		res.Changed[keep], res.ChangedIDs[keep] = res.Changed[i], id
		keep++
	}
	res.Changed, res.ChangedIDs = res.Changed[:keep], res.ChangedIDs[:keep]
	return nil
}

// withMoved returns remade (outputLacks's keys) with the key of every
// table and name unit in units added, for dropUnread: in a plan that
// shifts rows or columns or renames a sheet, a table or name an op
// moved may read as the input did by the end (moved and moved back),
// and R1 lists only what reads differently. remade is not modified.
func withMoved(remade map[string]bool, units []ops.Unit) map[string]bool {
	out := maps.Clone(remade)
	for _, u := range units {
		if u.Kind != ops.UnitTable && u.Kind != ops.UnitName {
			continue
		}
		ref, err := model.ParseRef(u.ID)
		if err != nil || ref.Kind != model.RefTable && ref.Kind != model.RefName {
			continue
		}
		if out == nil {
			out = map[string]bool{}
		}
		out[unitKey(ref.Kind, ref.Sheet, ref.Name)] = true
	}
	return out
}

// dropSameReads removes from res.Changed (and res.ChangedIDs) every unit
// a later op of the plan may have put back that read shows in input
// exactly as in output (R1: changed lists what the input lacked or reads
// differently): a range listed only for a hyperlink location
// (ops.Unit.Link), compared by its cells and hyperlinks (linkRange),
// and a sheet, compared by everything read shows of it (sheetRead). A
// sheet renamed there and back, or whose references to such a sheet
// were rewritten there and back, reads as it did. Only those units are
// read, each once in each package; a unit either package cannot show
// reads differently.
func dropSameReads(res *Result, input, output []byte) error {
	kinds := map[string]ops.UnitKind{}
	for _, u := range res.Units {
		if u.Kind == ops.UnitRange && u.Link || u.Kind == ops.UnitSheet {
			kinds[u.ID] = u.Kind
		}
	}
	if len(kinds) == 0 {
		return nil
	}
	var links, sheets []string
	for _, id := range res.ChangedIDs {
		switch kind, ok := kinds[id]; {
		case ok && kind == ops.UnitRange:
			links = append(links, id)
		case ok:
			sheets = append(sheets, id)
		}
	}
	was, err := shownUnits(input, links, sheets)
	if err != nil {
		return err
	}
	now, err := shownUnits(output, links, sheets)
	if err != nil {
		return err
	}
	keep := 0
	for i, id := range res.ChangedIDs {
		if _, ok := kinds[id]; ok {
			if h := was[id]; h != "" && h == now[id] {
				continue
			}
		}
		res.Changed[keep], res.ChangedIDs[keep] = res.Changed[i], id
		keep++
	}
	res.Changed, res.ChangedIDs = res.Changed[:keep], res.ChangedIDs[:keep]
	return nil
}

// shownUnits returns, by id, the hash of what read shows in data of the
// ranges links (shownLinks) and of the sheets (shownReader.shown), and
// nothing for one it cannot show. It holds one sheet of data at a time.
func shownUnits(data []byte, links, sheets []string) (map[string]string, error) {
	out, err := shownLinks(data, links)
	if err != nil || len(sheets) == 0 {
		return out, err
	}
	r := &shownReader{data: data, book: read.NewBookReader(data, read.Options{})}
	defer r.book.Close()
	for _, id := range sheets {
		b, ok, err := r.shown(id)
		if err != nil {
			return nil, err
		}
		if ok {
			out[id] = cli.Hash(b)
		}
	}
	return out, nil
}

// shownLinks returns, by id, the hash of what read shows in data of the
// cells and hyperlinks of each range of ids (linkRange), and nothing for
// one it cannot show (a range on a sheet data lacks).
func shownLinks(data []byte, ids []string) (map[string]string, error) {
	out := make(map[string]string, len(ids))
	err := read.Ranges(data, ids, read.RangesRequest{Limit: read.DefaultLimit, Hyperlinks: true}, read.Options{}, func(i int, r read.RangeRead, err error) error {
		if err != nil {
			return nil // a range read cannot show reads differently
		}
		b, err := cli.Marshal(linkRange{Cells: r.Cells, Truncated: r.Truncated, Hyperlinks: r.Hyperlinks})
		if err != nil {
			return err
		}
		out[ids[i]] = cli.Hash(b)
		return nil
	})
	return out, err
}

// shownReader reads what dropSameReads compares of a sheet in one
// package, which book opens once; its workbook summary is read once, on
// the first sheet asked.
type shownReader struct {
	data []byte
	book *read.BookReader
	// entries are the summary's sheets by id, nil until it is read.
	entries map[string]read.SheetEntry
}

// shown returns what read shows of sheet id in r's package, as JSON, and
// false when the package cannot show it (a sheet it lacks).
func (r *shownReader) shown(id string) ([]byte, bool, error) {
	s, ok := r.sheet(id)
	if !ok {
		return nil, false, nil
	}
	b, err := cli.Marshal(s)
	return b, err == nil, err
}

// sheet returns sheetRead of sheet id ("sheet:Budget") in r's package,
// and false when the package has no such sheet or cannot read it.
func (r *shownReader) sheet(id string) (sheetRead, bool) {
	if r.entries == nil {
		wb, err := read.Workbook(r.data, read.Options{})
		if err != nil {
			return sheetRead{}, false // an unreadable package reads differently
		}
		r.entries = make(map[string]read.SheetEntry, len(wb.Sheets))
		for _, e := range wb.Sheets {
			if _, dup := r.entries[e.ID]; !dup {
				r.entries[e.ID] = e
			}
		}
	}
	e, ok := r.entries[id]
	if !ok {
		return sheetRead{}, false
	}
	c, err := r.book.Cells(read.CellsRequest{Sheet: e.ID, Styles: true})
	if err != nil {
		return sheetRead{}, false
	}
	c.Base, c.ValuesStale = "", false // the package's, not the sheet's
	cm, err := r.book.Comments(e.Name)
	if err != nil {
		return sheetRead{}, false
	}
	return sheetRead{Entry: e, Cells: c, Comments: cm.Comments, CommentNotes: cm.Notes}, true
}

// linkRange is what dropSameReads compares of a range listed for a
// hyperlink location: what read --range shows of its cells and its
// hyperlinks.
type linkRange struct {
	Cells      *read.CellMap         `json:"cells"`
	Truncated  *read.Truncated       `json:"truncated,omitempty"`
	Hyperlinks []read.HyperlinkEntry `json:"hyperlinks"`
}

// sheetRead is what dropSameReads compares of a sheet: its summary
// entry, read --sheet with --detail styles and no limit (without the
// package's base and values_stale), and read --kind comments --sheet.
type sheetRead struct {
	Entry        read.SheetEntry     `json:"entry"`
	Cells        *read.CellsResult   `json:"cells"`
	Comments     []read.CommentEntry `json:"comments"`
	CommentNotes []model.Note        `json:"comment_notes"`
}
