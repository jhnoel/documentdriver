package build

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// The list plan (rulings B14, B18: create never ignores an attribute
// read writes). Before create places a paragraph, Plan reads every list
// paragraph of the document, story by story in document order, and
// derives one numbering definition per data-list (per list element
// when it has none):
//
//   - data-level is the paragraph's w:ilvl in that definition;
//   - each level takes the format (type, <ul>, data-format) and start of
//     the first list at it; a later list of the data-list at that level
//     with another format is refused at data-list, and one whose start is
//     not the number the definition continues with is refused at start;
//   - a level's text (w:lvlText) is the data-level-text of the lists at
//     it; two lists of the data-list at one level with different texts
//     are refused at data-level-text, and a level no list gives one has
//     the template's ("%N.", "•", nothing for none). data-marker is
//     derived from the level text and never read;
//   - a level no list of the data-list is at takes the kind of the
//     definition's first list in document order (rulings B20, B25): its
//     format (a bullet for <ul>, the type's or data-format's format for
//     <ol>), that format's template text ("•", "%N.", nothing for none)
//     and start 1, never another level's start. A definition whose lists
//     are a <ul> at level 0 and an <ol> at level 2 bullets level 1. A
//     level text may name such a level (tdf148455_1's %1.%2.%3. at level
//     2), so create writes one, and the first list's kind is what each
//     <ol> or <ul> has always given its definition's levels.
//
// Counters run as read counts them for a definition create writes (one
// w:num per w:abstractNum, no restart overrides): within a story, an
// item at a level counts on from the last item at that level of its
// definition, or starts at the level's start, and resets every deeper
// level.

// ownKey is the definition key of a list without a data-list: its list
// element.
func ownKey(a html.ListAttrs) string { return "#" + strconv.FormatUint(uint64(a.ID), 10) }

// planKey is the definition key of a list in a plan: its data-list, or
// its own.
func planKey(a html.ListAttrs) string {
	if a.Key.OK {
		return "=" + a.Key.V
	}
	return ownKey(a)
}

// planLevel is one level of a planned definition.
type planLevel struct {
	set    bool
	format string
	start  uint32
	// text is the level text a list at this level gave, when one did.
	text html.Opt[string]
}

// planDef is a planned numbering definition.
type planDef struct {
	levels [maxLevels]planLevel
	// kind is the format of the definition's first list, the format of
	// every level no list is at.
	kind string
}

// maxLevels is the number of levels of a numbering definition.
const maxLevels = 9

// unusedStart is the start of a level no list is at (ruling B20); its
// format is the definition's kind and its text templateLabel's for it.
const unusedStart = 1

// Plan derives the numbering definitions of stories, the list
// paragraphs of each story (the body, then each header and footer) in
// document order, for Apply. A list attribute it cannot build is an
// AttributeError naming it.
func (l *Lists) Plan(stories [][]html.ListAttrs) error {
	defs := map[string]*planDef{}
	var order []string
	for _, story := range stories {
		for _, a := range story {
			if a.Continuation {
				continue
			}
			if a.Level >= maxLevels {
				return contentErr("DOCX lists support at most nine levels")
			}
			key := planKey(a)
			d := defs[key]
			if d == nil {
				d = &planDef{kind: a.Format}
				defs[key] = d
				order = append(order, key)
			}
			lv := &d.levels[a.Level]
			switch {
			case !lv.set:
				lv.set, lv.format, lv.start = true, a.Format, a.Start
			case lv.format != a.Format:
				return &AttributeError{Attr: "data-list", Msg: fmt.Sprintf("%q: level %d of this list is %s in an earlier list and %s here; a level of one list has one format", a.Key.V, a.Level, lv.format, a.Format)}
			}
			switch {
			case !a.LevelText.OK:
			case !lv.text.OK:
				lv.text = a.LevelText
			case lv.text.V != a.LevelText.V:
				return &AttributeError{Attr: "data-level-text", Msg: fmt.Sprintf("%q: level %d of data-list %q has the level text %q in an earlier list; a level of one list has one level text (list.set changes a list's levels)", a.LevelText.V, a.Level, a.Key.V, lv.text.V)}
			}
		}
	}
	for _, d := range defs {
		for i := range d.levels {
			if !d.levels[i].set {
				d.levels[i].format, d.levels[i].start = d.kind, unusedStart
			}
		}
	}
	for _, story := range stories {
		if err := count(story, defs); err != nil {
			return err
		}
	}
	l.plan, l.order = map[string][]ListLevel{}, order
	for _, key := range order {
		l.plan[key] = definitionLevels(defs[key])
	}
	return nil
}

// count counts the items of one story as read will, checking each list's
// start against the number its definition continues with.
func count(story []html.ListAttrs, defs map[string]*planDef) error {
	counters := map[string]*[maxLevels]int64{}
	counted := map[string]*[maxLevels]bool{}
	seen := map[uint32]bool{}
	for _, a := range story {
		if a.Continuation {
			continue
		}
		key := planKey(a)
		d := defs[key]
		if counters[key] == nil {
			counters[key], counted[key] = &[maxLevels]int64{}, &[maxLevels]bool{}
		}
		c, on := counters[key], counted[key]
		next := int64(d.levels[a.Level].start)
		if on[a.Level] {
			next = c[a.Level] + 1
		}
		if !seen[a.ID] {
			seen[a.ID] = true
			if a.StartSet && int64(a.Start) != next {
				return &AttributeError{Attr: "start", Msg: fmt.Sprintf("%d: this list continues data-list %q, whose next number at level %d is %d: write start=\"%d\" or leave start out", a.Start, a.Key.V, a.Level, next, next)}
			}
		}
		c[a.Level], on[a.Level] = next, true
		for deeper := a.Level + 1; deeper < maxLevels; deeper++ {
			on[deeper] = false
		}
	}
	return nil
}

// definitionLevels are the nine levels of planned definition d: the
// template's indents, each level's format and start, and its level text
// (the one a list gave, else the template's).
func definitionLevels(d *planDef) []ListLevel {
	out := TemplateLevels("decimal", 1)
	for i, lv := range d.levels {
		out[i].Format, out[i].Start = lv.format, lv.start
		out[i].Label = templateLabel(lv.format, i)
		if lv.text.OK {
			out[i].Label = lv.text.V
		}
	}
	return out
}

// ListParagraphs appends the list membership of every list paragraph of
// blocks, table cells included, to out in document order: one story's
// input to Plan.
func ListParagraphs(out []html.ListAttrs, blocks []Block) []html.ListAttrs {
	for _, b := range blocks {
		if b.Table != nil {
			for _, r := range b.Table.Rows {
				for _, c := range r.Cells {
					out = ListParagraphs(out, c.Blocks)
				}
			}
			continue
		}
		if b.Para != nil && b.Para.Attrs.List.OK {
			out = append(out, b.Para.Attrs.List.V)
		}
	}
	return out
}
