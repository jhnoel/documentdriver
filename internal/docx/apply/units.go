package apply

import (
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// ChangedUnits builds the edit result's changed and deleted lists
// (docs/contract.md, section 4) by reading the document before and after
// the plan through the read side, as pptx does: nothing comes from what
// the operations reported. One entry per unit, in read's shape and under
// read's key for a unit's own address, id:
//
//   - a new paragraph, or one whose read differs (its element in the
//     markup, with its list label; for one read does not show, in a
//     text box, its bytes: rulings R1, R3), as {id, html}, html its
//     markup in the document read, or as {id} alone when read does not
//     show it;
//   - a table whose structure or format changed, as read's tables entry;
//   - a section whose properties changed, or whose headers' or
//     footers' content outside their addressed paragraphs reads
//     differently (a paragraph with no stored id: ruling B38), as
//     read's sections entry;
//   - a new or changed comment thread, as read's comments entry.
//
// Deleted are the paragraphs and comments that are gone. Tables and
// sections are addressed by position, so one that was removed shows as a
// change of those after it.
//
// With idsOnly each entry is the unit's address alone. A plan that
// changed nothing has no output model and no units. before are the
// input's units, read from apply's model of it (Options.Input); the
// output's model and the paragraphs' markup are apply's too.
func ChangedUnits(before read.Object, res *Result, idsOnly bool) (changed []any, deleted []string) {
	var now read.Object
	if res.Output != nil {
		now = read.Units(res.Output)
	}
	var kept Kept
	return UnitChanges(before, now, res.Changed, res.Deleted, res.Markup, idsOnly, res.SameSection, &kept)
}

// Kept counts the tables, sections and comment threads read shows the
// same before and after a plan (the result's unchanged counts).
type Kept struct{ Tables, Sections, Comments int }

// UnitChanges is ChangedUnits over two documents' units (read.Units):
// now is nil when a plan changed nothing, and then every unit of before
// is unchanged. paras, gone and markup are the changed and deleted
// paragraphs and the changed ones' markup (Compare,
// view.AffectedMarkup). The counts of units left as they were go into
// kept. sameSection, when not nil, also judges a section entry read shows
// the same (its headers and footers outside their addressed paragraphs,
// ruling B38). docx diff calls it for two documents.
func UnitChanges(before, now read.Object, paras, gone []string, markup map[string]string, idsOnly bool, sameSection func(old, now read.Object) bool, kept *Kept) (changed []any, deleted []string) {
	changed, deleted = []any{}, append([]string{}, gone...)
	counts := map[string]*int{"tables": &kept.Tables, "sections": &kept.Sections, "comments": &kept.Comments}
	if now == nil {
		for kind, n := range counts {
			list, _ := before[kind].([]any)
			*n = len(list)
		}
		return changed, deleted
	}
	for _, id := range paras {
		// A paragraph read does not show (one in a text box, inside a
		// placeholder) is listed as {"id"} alone (rulings B15, R3).
		html, shown := markup[id]
		switch {
		case idsOnly:
			changed = append(changed, id)
		case !shown:
			changed = append(changed, read.Object{"id": id})
		default:
			changed = append(changed, read.Object{"id": id, "html": html})
		}
	}
	for _, kind := range []string{"tables", "sections", "comments"} {
		was := byID(before[kind])
		is := byID(now[kind])
		list, _ := now[kind].([]any)
		for _, u := range list {
			unit, ok := u.(read.Object)
			if !ok {
				continue
			}
			id, _ := unit["id"].(string)
			if old, had := was[id]; had && same(old, unit) && (kind != "sections" || sameSection == nil || sameSection(old, unit)) {
				*counts[kind]++
				continue
			}
			if idsOnly {
				changed = append(changed, id)
			} else {
				changed = append(changed, unit)
			}
		}
		if kind == "comments" {
			gone, _ := before[kind].([]any)
			for _, u := range gone {
				if unit, ok := u.(read.Object); ok {
					if id, _ := unit["id"].(string); is[id] == nil {
						deleted = append(deleted, id)
					}
				}
			}
		}
	}
	return changed, deleted
}

// byID indexes a read list's entries by their address.
func byID(list any) map[string]read.Object {
	out := map[string]read.Object{}
	items, _ := list.([]any)
	for _, u := range items {
		if unit, ok := u.(read.Object); ok {
			if id, ok := unit["id"].(string); ok {
				out[id] = unit
			}
		}
	}
	return out
}

// same reports whether two read entries are equal as read prints them.
func same(a, b read.Object) bool {
	x, err1 := read.Encode(a, false)
	y, err2 := read.Encode(b, false)
	return err1 == nil && err2 == nil && x == y
}

// sameStories reports whether what read shows of the headers and
// footers of section entry old before the plan, outside their addressed
// paragraphs, is what it shows of those of entry now after it
// (Result's stories, by each entry's index).
func sameStories(res *Result, old, now read.Object) bool {
	i, ok1 := old["index"].(int)
	j, ok2 := now["index"].(int)
	if !ok1 || !ok2 {
		return true // no index: nothing to compare, as before B38
	}
	a, hadA := res.storiesBefore[i]
	b, hadB := res.storiesAfter[j]
	return hadA == hadB && a == b
}

// SameSection reports whether section entry old of the input and now of
// the output show their headers and footers alike outside their
// addressed paragraphs (sameStories; ruling B38), for UnitChanges.
func (r *Result) SameSection(old, now read.Object) bool { return sameStories(r, old, now) }
