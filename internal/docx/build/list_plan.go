package build

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// The list plan (ruling B14: create never ignores an attribute read
// writes). Before create places a paragraph, Plan reads every list
// paragraph of the document, story by story in document order, and
// derives one numbering definition per data-list (per list element
// when it has none):
//
//   - data-level is the paragraph's w:ilvl in that definition;
//   - each level takes the format (type, <ul>, data-format) and start of
//     the first list at it; a later list of the data-list at that level
//     with another format is refused at data-list, and one whose start is
//     not the number the definition continues with is refused at start;
//   - levels no list uses take the first used level's format and start,
//     as the template gives every level the list's;
//   - a level's text is the template's ("%N.", "•", nothing for none)
//     unless the data-marker read wrote on its items says otherwise and
//     one level text gives every one of those markers with the counters
//     this definition counts (model.ExpandLevelText, as read renders a
//     marker); then it is that text. A marker no level text gives is
//     derived, as before: it is not built and not refused.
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
	// items are the markers read wrote at this level and the counters of
	// levels 0..level that give each.
	items []markedItem
}

// markedItem is a list item's data-marker and the counter of each level
// up to its own when it is counted.
type markedItem struct {
	marker string
	values []int64
}

// planDef is a planned numbering definition.
type planDef struct {
	levels [maxLevels]planLevel
	// first is the first level a list used, -1 before one did.
	first int
}

// maxLevels is the number of levels of a numbering definition.
const maxLevels = 9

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
				d = &planDef{first: -1}
				defs[key] = d
				order = append(order, key)
			}
			lv := &d.levels[a.Level]
			switch {
			case !lv.set:
				lv.set, lv.format, lv.start = true, a.Format, a.Start
				if d.first < 0 {
					d.first = int(a.Level)
				}
			case lv.format != a.Format:
				return &AttributeError{Attr: "data-list", Msg: fmt.Sprintf("%q: level %d of this list is %s in an earlier list and %s here; a level of one list has one format", a.Key.V, a.Level, lv.format, a.Format)}
			}
		}
	}
	for _, d := range defs {
		for i := range d.levels {
			if !d.levels[i].set {
				first := d.levels[d.first]
				d.levels[i].format, d.levels[i].start = first.format, first.start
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
// start against the number its definition continues with, and records
// each marker read wrote with the counters that must give it.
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
		if a.Marker.OK {
			values := make([]int64, a.Level+1)
			for k := range values {
				values[k] = int64(d.levels[k].start)
				if on[k] {
					values[k] = c[k]
				}
			}
			lv := &d.levels[a.Level]
			lv.items = append(lv.items, markedItem{marker: a.Marker.V, values: values})
		}
	}
	return nil
}

// definitionLevels are the nine levels of planned definition d: the
// template's indents, each level's format and start, and its level text.
func definitionLevels(d *planDef) []ListLevel {
	out := TemplateLevels("decimal", 1)
	formats := make([]string, maxLevels)
	for i, lv := range d.levels {
		formats[i] = lv.format
	}
	for i, lv := range d.levels {
		out[i].Format, out[i].Start = lv.format, lv.start
		out[i].Label = templateLabel(lv.format, i)
		if text, ok := markerText(lv.items, i, formats); ok {
			out[i].Label = text
		}
	}
	return out
}

// markerText is the level text of level, of format formats[level], that
// gives every item's marker with its counters, derived from the first:
// its runs of letters and digits, from the last, are the counters of
// level, level-1, ... where they spell them, and the rest is literal
// text. It requires the level's own counter when the marker has letters
// or digits (a marker of none is literal text), and gives false when there
// are no items, the format is bullet (read shows "•" whatever the text),
// or one text does not give them all.
func markerText(items []markedItem, level int, formats []string) (string, bool) {
	if len(items) == 0 || formats[level] == "bullet" {
		return "", false
	}
	first := items[0]
	var text string
	if formats[level] == "none" {
		text = first.marker
	} else {
		var ok bool
		if text, ok = counterText(first, level, formats); !ok {
			return "", false
		}
	}
	for _, it := range items {
		if render(text, it, formats) != it.marker {
			return "", false
		}
	}
	return text, true
}

// counterText reads item's marker as a level text of level: see
// markerText. A literal % is not taken (it would read as a counter).
func counterText(item markedItem, level int, formats []string) (string, bool) {
	rs := []rune(item.marker)
	var parts []string // the text's pieces, last first
	k, own := level, false
	for end := len(rs); end > 0; {
		start := end
		for start > 0 && ascii.IsAlnum(rs[start-1]) {
			start--
		}
		if start == end {
			if rs[end-1] == '%' {
				return "", false
			}
			parts = append(parts, string(rs[end-1]))
			end--
			continue
		}
		tok := string(rs[start:end])
		if k >= 0 && tok == model.FormatNumber(item.values[k], formats[k]) {
			own = own || k == level
			parts = append(parts, "%"+strconv.Itoa(k+1))
			k--
		} else {
			parts = append(parts, tok)
		}
		end = start
	}
	if !own && slices.ContainsFunc(rs, ascii.IsAlnum) {
		return "", false
	}
	var b strings.Builder
	for _, part := range slices.Backward(parts) {
		b.WriteString(part)
	}
	return b.String(), true
}

// render is the marker level text gives item, as read renders it.
func render(text string, item markedItem, formats []string) string {
	if formats[len(item.values)-1] == "none" {
		return strings.TrimSpace(text)
	}
	return model.ExpandLevelText(text, func(ref uint32) (string, bool) {
		if int(ref) >= len(item.values) {
			return "", false
		}
		return model.FormatNumber(item.values[ref], formats[ref]), true
	})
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
