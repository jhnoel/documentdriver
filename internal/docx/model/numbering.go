package model

import (
	"iter"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// List numbering, ported from docxdriver's html/ctx.rs (itself a port of
// the reference engine's numbering module): the effective numId and level
// come from direct w:numPr or the paragraph style's w:basedOn chain;
// counters chain by abstractNumId; a startOverride restarts once per (numId,
// level); a lvlOverride's w:lvl replaces the level. The Current and Baseline
// views count only the paragraphs accept-all and reject-all leave, by the
// properties those leave (see SettledAway). Every bullet is "•".

// SettledAway reports whether settling v's revisions takes the paragraph's
// mark away, so it is not one of that view's paragraphs: accept-all
// (Current) joins a paragraph with a deleted mark into the next, reject-all
// (Baseline) does that with an inserted mark or drops the paragraph. The
// All view keeps every paragraph.
func SettledAway(p *tree.Node, v View) bool {
	switch v {
	case Current:
		return ParagraphMarkDel(p) != nil && ParagraphJoinTarget(p) != nil
	case Baseline:
		return ParagraphMarkIns(p) != nil && (ParagraphJoinTarget(p) != nil || RejectedInsertionVanishes(p))
	}
	return false
}

// NumberingPartName returns the numbering part of the main document: the
// target of its first internal relationship whose type ends in
// "/numbering", else numbering.xml beside it.
func (p *Package) NumberingPartName() string {
	main := p.DocumentPartName()
	if x, ok := p.Part(RelsPartFor(main)); ok {
		// Any element with a matching Type counts, as in docxdriver.
		found, done := "", false
		x.Doc.Node().Walk(func(n *tree.Node) bool {
			if done {
				return false
			}
			t, ok := Attr(n, "Type")
			if !ok || !strings.HasSuffix(t, "/numbering") || AttrOr(n, "TargetMode") == "External" {
				return true
			}
			if target, ok := Attr(n, "Target"); ok {
				found, done = ResolveRelTarget(main, target), true
				return false
			}
			return true
		})
		if done {
			return found
		}
	}
	return p.SiblingPart("numbering.xml")
}

type levelDef struct {
	fmt     string
	text    string
	hasText bool // w:lvlText with a w:val: text is stored
	start   int64
	restart uint32
	hasRst  bool
}

type levelOverride struct {
	start    int64
	hasStart bool
	level    *levelDef
}

type numDef struct {
	abstractID string
	overrides  map[uint32]*levelOverride
}

type styleNumbering struct {
	numID      string
	hasNumID   bool
	ilvl       uint32
	hasIlvl    bool
	basedOn    string
	hasBasedOn bool
}

// Numbering holds the numbering and paragraph-style tables of a package.
type Numbering struct {
	abstracts map[string]map[uint32]*levelDef
	nums      map[string]*numDef
	styles    map[string]*styleNumbering
}

// LoadNumbering reads the numbering part and the paragraph styles' numbering.
// Parts that are absent or not well formed contribute nothing.
func LoadNumbering(p *Package) *Numbering {
	t := &Numbering{
		abstracts: map[string]map[uint32]*levelDef{},
		nums:      map[string]*numDef{},
		styles:    map[string]*styleNumbering{},
	}
	if x, ok := p.Part(p.NumberingPartName()); ok {
		t.parseNumbering(x)
	}
	if x, ok := p.Part(p.StylesPartName()); ok {
		t.parseStyles(x)
	}
	return t
}

// parseLevel returns the level definition of a w:lvl element, defaulting to decimal from 1.
func parseLevel(lvl *tree.Node) *levelDef {
	d := &levelDef{fmt: "decimal", start: 1}
	for c := range lvl.ChildrenSeq() {
		switch {
		case IsW(c, "numFmt"):
			if v, ok := Attr(c, "val"); ok {
				d.fmt = v
			}
		case IsW(c, "lvlText"):
			if v, ok := Attr(c, "val"); ok {
				d.text = v
				d.hasText = true
			}
		case IsW(c, "lvlRestart"):
			v, _ := Attr(c, "val")
			d.restart, d.hasRst = ParseU32(v)
		case IsW(c, "start"):
			if v, ok := Attr(c, "val"); ok {
				if n, ok := ParseI64(v); ok {
					d.start = n
				}
			}
		}
	}
	return d
}

// parseNumbering parses the numbering part x into the numbering's abstracts and nums.
func (t *Numbering) parseNumbering(x *XML) {
	x.Doc.Node().Walk(func(n *tree.Node) bool {
		switch {
		case IsW(n, "abstractNum"):
			id, ok := Attr(n, "abstractNumId")
			if !ok {
				return true
			}
			levels := t.abstracts[id]
			if levels == nil {
				levels = map[uint32]*levelDef{}
				t.abstracts[id] = levels
			}
			for lvl := range n.ChildrenSeq() {
				if !IsW(lvl, "lvl") {
					continue
				}
				v, _ := Attr(lvl, "ilvl")
				if il, ok := ParseU32(v); ok {
					levels[il] = parseLevel(lvl)
				}
			}
		case IsW(n, "num"):
			numID, ok := Attr(n, "numId")
			if !ok {
				return true
			}
			var abstractID string
			hasAbstract := false
			overrides := map[uint32]*levelOverride{}
			for c := range n.ChildrenSeq() {
				switch {
				case IsW(c, "abstractNumId"):
					abstractID, hasAbstract = Attr(c, "val")
				case IsW(c, "lvlOverride"):
					v, _ := Attr(c, "ilvl")
					il, ok := ParseU32(v)
					if !ok {
						continue
					}
					o := &levelOverride{}
					for in := range c.ChildrenSeq() {
						switch {
						case IsW(in, "startOverride"):
							v, _ := Attr(in, "val")
							o.start, o.hasStart = ParseI64(v)
						case IsW(in, "lvl"):
							o.level = parseLevel(in)
						}
					}
					overrides[il] = o
				}
			}
			if hasAbstract {
				t.nums[numID] = &numDef{abstractID: abstractID, overrides: overrides}
			}
		}
		return true
	})
}

// parseStyles parses the paragraph styles' numbering in styles part x.
func (t *Numbering) parseStyles(x *XML) {
	x.Doc.Node().Walk(func(n *tree.Node) bool {
		if !IsW(n, "style") {
			return true
		}
		if typ, ok := Attr(n, "type"); !ok || typ != "paragraph" {
			return true
		}
		id, ok := Attr(n, "styleId")
		if !ok {
			return true
		}
		e := &styleNumbering{}
		for c := range n.ChildrenSeq() {
			switch {
			case IsW(c, "basedOn"):
				e.basedOn, e.hasBasedOn = Attr(c, "val")
			case IsW(c, "pPr"):
				for prop := range c.ChildrenSeq() {
					if !IsW(prop, "numPr") {
						continue
					}
					for np := range prop.ChildrenSeq() {
						switch {
						case IsW(np, "numId"):
							e.numID, e.hasNumID = Attr(np, "val")
						case IsW(np, "ilvl"):
							v, _ := Attr(np, "val")
							e.ilvl, e.hasIlvl = ParseU32(v)
						}
					}
				}
			}
		}
		t.styles[id] = e
		return true
	})
}

// effectiveLevel is the level definition of (numID, level): a lvlOverride's
// w:lvl wins over the abstract definition.
func (t *Numbering) effectiveLevel(numID string, level uint32) *levelDef {
	num := t.nums[numID]
	if num == nil {
		return nil
	}
	if o := num.overrides[level]; o != nil && o.level != nil {
		return o.level
	}
	return t.abstracts[num.abstractID][level]
}

// startOverride returns the level start override of numID and level, if present.
func (t *Numbering) startOverride(numID string, level uint32) (int64, bool) {
	if num := t.nums[numID]; num != nil {
		if o := num.overrides[level]; o != nil && o.hasStart {
			return o.start, true
		}
	}
	return 0, false
}

// effectiveStart returns the start of numID and level, defaulting to 1.
func (t *Numbering) effectiveStart(numID string, level uint32) int64 {
	if s, ok := t.startOverride(numID, level); ok {
		return s
	}
	if d := t.effectiveLevel(numID, level); d != nil {
		return d.start
	}
	return 1
}

// resolveStyle walks a style's w:basedOn chain (at most 32 steps) to the
// first style with a numId.
func (t *Numbering) resolveStyle(id string) (string, uint32, bool) {
	cur := id
	for range 32 {
		e := t.styles[cur]
		if e == nil {
			return "", 0, false
		}
		if e.hasNumID {
			if e.hasIlvl {
				return e.numID, e.ilvl, true
			}
			return e.numID, 0, true
		}
		if !e.hasBasedOn {
			return "", 0, false
		}
		cur = e.basedOn
	}
	return "", 0, false
}

// continuationPrefix marks a bookmark that makes its paragraph a
// continuation of a list item ("_docxdriver_cont_<numId>_<level>").
const continuationPrefix = "_docxdriver_cont_"

// continuationMembership reads the first continuation bookmark directly in
// the paragraph; a malformed one gives no membership.
func continuationMembership(p *tree.Node) (string, uint32, bool) {
	for n := range p.ChildrenSeq() {
		if !IsW(n, "bookmarkStart") {
			continue
		}
		name, ok := Attr(n, "name")
		if !ok {
			continue
		}
		rest, ok := strings.CutPrefix(name, continuationPrefix)
		if !ok {
			continue
		}
		parts := strings.Split(rest, "_")
		if len(parts) < 2 {
			return "", 0, false
		}
		level, ok := ParseU32(parts[1])
		if !ok {
			return "", 0, false
		}
		return parts[0], level, true
	}
	return "", 0, false
}

// paragraphNumbering is a paragraph's effective (numId, level): a
// continuation bookmark, else direct w:numPr with a numId, else its style's.
func (t *Numbering) paragraphNumbering(p *tree.Node, v View) (string, uint32, bool) {
	if id, level, ok := continuationMembership(p); ok {
		return id, level, true
	}
	ppr := PropertyBag(p, "pPr", v == Baseline)
	if ppr == nil {
		return "", 0, false
	}
	if numPr := ChildW(ppr, "numPr"); numPr != nil {
		var numID string
		hasNum := false
		var ilvl uint32
		for c := range numPr.ChildrenSeq() {
			switch {
			case IsW(c, "numId"):
				numID, hasNum = Attr(c, "val")
			case IsW(c, "ilvl"):
				v, _ := Attr(c, "val")
				ilvl, _ = ParseU32(v)
			}
		}
		if hasNum {
			return numID, ilvl, true
		}
	}
	ps := ChildW(ppr, "pStyle")
	if ps == nil {
		return "", 0, false
	}
	style, ok := Attr(ps, "val")
	if !ok {
		return "", 0, false
	}
	return t.resolveStyle(style)
}

// ListMarkers returns the rendered list label of every numbered story
// paragraph under scope ("1.", "a)", "•", ...) as view v counts them. A
// paragraph whose label is empty has none; one whose label is not built
// (maxRoman) has "".
func (t *Numbering) ListMarkers(scope *tree.Node, v View) map[*tree.Node]string {
	if scope == nil || len(t.nums) == 0 {
		return map[*tree.Node]string{}
	}
	return t.MarkersOf(ParagraphsIn(scope), v)
}

// MarkersOf is ListMarkers of one story's paragraphs, given in order.
func (t *Numbering) MarkersOf(paras []Paragraph, v View) map[*tree.Node]string {
	markers := map[*tree.Node]string{}
	if len(t.nums) == 0 {
		return markers
	}
	// Counters chain by abstractNumId; a slot absent from the map is
	// docxdriver's None.
	counters := map[string]map[uint32]int64{}
	applied := map[string]map[uint32]bool{}
	for _, para := range paras {
		p := para.Node
		if SettledAway(p, v) {
			continue
		}
		numID, level, ok := t.paragraphNumbering(p, v)
		if !ok {
			continue
		}
		if _, _, cont := continuationMembership(p); cont {
			continue
		}
		if numID == "0" || t.effectiveLevel(numID, level) == nil {
			continue
		}
		key := t.nums[numID].abstractID
		slots := counters[key]
		if slots == nil {
			slots = map[uint32]int64{}
			counters[key] = slots
		}
		if applied[numID] == nil {
			applied[numID] = map[uint32]bool{}
		}
		if start, ok := t.startOverride(numID, level); ok && !applied[numID][level] {
			slots[level] = start
			applied[numID][level] = true
		} else if cur, ok := slots[level]; !ok {
			slots[level] = t.effectiveStart(numID, level)
		} else {
			slots[level] = cur + 1
		}
		for idx := range slots {
			if idx <= level {
				continue
			}
			d := t.effectiveLevel(numID, idx)
			if d == nil || !d.hasRst || d.restart == level+1 {
				delete(slots, idx)
			}
		}
		if label, built := t.renderLabel(numID, level, slots); label != "" || !built {
			markers[p] = label
		}
	}
	return markers
}

// renderLabel expands the level's lvlText: %1..%9 become the formatted
// counter of levels 0..8 (an uncounted level shows its start value).
// Bullets are "•"; the "none" format is the literal text. A text
// LevelTextFault refuses (%0, a placeholder above the level, a stray %)
// has no label: no source says what Word shows for it (ruling B26).
// built is false for a label that is not built: one that shows a Roman
// numeral above maxRoman.
func (t *Numbering) renderLabel(numID string, level uint32, counters map[uint32]int64) (label string, built bool) {
	d := t.effectiveLevel(numID, level)
	if d == nil {
		return "", true
	}
	if d.fmt == "bullet" {
		return "•", true
	}
	if d.fmt == "none" {
		return strings.TrimSpace(d.text), true
	}
	if markerUnknown(d.fmt, d.text, level) {
		return "", true
	}
	built = true
	label = ExpandLevelText(d.text, func(ref uint32) (string, bool) {
		rd := t.effectiveLevel(numID, ref)
		if rd == nil {
			return "", false
		}
		val, ok := counters[ref]
		if !ok {
			val = t.effectiveStart(numID, ref)
		}
		number, ok := FormatNumber(val, rd.fmt)
		built = built && ok
		return number, ok
	})
	if !built {
		return "", false
	}
	return label, true
}

// markerUnknown reports whether the marker of a level of number format
// format and level text text at level is not derived (ruling B26): its
// numbers are expanded from a text LevelTextFault refuses (%0, a
// placeholder above the level, a stray %), for which no source says
// what Word shows. A bullet ("•") and the none format (the text as it
// is) expand nothing, so their markers are derived.
func markerUnknown(format, text string, level uint32) bool {
	if format == "bullet" || format == "none" {
		return false
	}
	_, bad := LevelTextFault(text, int(level))
	return bad
}

// ExpandLevelText is a level text (w:lvlText) with each placeholder %1..%9
// replaced by number of levels 0..8 (a level number gives false for
// nothing), trimmed: a list marker as read shows it. The text is split by
// LevelTextParts; every other part, %0 included, is itself.
func ExpandLevelText(text string, number func(level uint32) (string, bool)) string {
	var b strings.Builder
	for p := range LevelTextParts(text) {
		if p.Placeholder && p.Digit > 0 {
			if n, ok := number(p.Digit - 1); ok {
				b.WriteString(n)
			}
			continue
		}
		b.WriteString(p.Text)
	}
	return strings.TrimSpace(b.String())
}

// LevelTextPart is one part of a level text (w:lvlText): a placeholder,
// a stray "%", or literal text.
type LevelTextPart struct {
	// Text is the part as written: the literal text, the placeholder's
	// "%" and digit, or the stray "%".
	Text string
	// Placeholder reports whether the part is a placeholder, "%" and one
	// digit; Digit is that digit. %n with n from 1 to 9 stands for the
	// number of level n-1; %0 names no level.
	Placeholder bool
	Digit       uint32
	// Stray reports whether the part is a "%" that begins no
	// placeholder: one before a character that is not a digit, or at the
	// end. No source says what Word shows for it.
	Stray bool
}

// LevelTextParts splits a level text into its parts, in order. It is the
// one parser of a level text (rulings B23, B26): read derives a list
// marker with it (ExpandLevelText), and LevelTextFault, which checks
// create's data-level-text and list.set's levels[].label, reads it, so
// the three agree on every string. A numbering definition has nine
// levels (w:ilvl 0 to 8), so a level's number is one digit and a
// placeholder is "%" followed by one digit: "%10" is the placeholder %1
// and the text "0". A "%" before no digit is a stray part of its own;
// every other character is literal text.
func LevelTextParts(text string) iter.Seq[LevelTextPart] {
	return func(yield func(LevelTextPart) bool) {
		lit := 0
		for i := 0; i < len(text); i++ {
			if text[i] != '%' {
				continue
			}
			if lit < i && !yield(LevelTextPart{Text: text[lit:i]}) {
				return
			}
			p := LevelTextPart{Text: "%", Stray: true}
			if i+1 < len(text) && ascii.IsDigit(rune(text[i+1])) {
				p = LevelTextPart{Text: text[i : i+2], Placeholder: true, Digit: uint32(text[i+1] - '0')}
				i++
			}
			if !yield(p) {
				return
			}
			lit = i + 1
		}
		if lit < len(text) {
			yield(LevelTextPart{Text: text[lit:]})
		}
	}
}

// LevelTextFault reports what is wrong with text as a new level text of
// a list level (0 to 8), the one rule create's data-level-text and
// list.set's levels[].label are checked by (ruling B26): each
// placeholder is %1 up to the level's own number (%<level+1>), and
// %0, a placeholder above the level and a stray "%" are refused, because
// no source says what Word shows for them. The message names the part,
// for the caller to put after the quoted text; bad is false for a text
// the rule accepts. A stored text the rule refuses is shown as stored,
// with no marker (Numbering.Markers).
func LevelTextFault(text string, level int) (msg string, bad bool) {
	own := "%" + strconv.Itoa(level+1)
	for p := range LevelTextParts(text) {
		switch {
		case p.Stray:
			return "names %, which is no level: a % in a level text is followed by a level's number, %1 to " + own, true
		case !p.Placeholder:
		case p.Digit == 0:
			return "names " + p.Text + ", which is no level: a level's number is %1 to %9", true
		case int(p.Digit) > level+1:
			return "names " + p.Text + " at level " + strconv.Itoa(level) + ": a level text shows the numbers of its own level and those above it, %1 to " + own, true
		}
	}
	return "", false
}

// FormatNumber formats v as a list marker shows a counter of number
// format f (w:numFmt): zero-padded decimal, letters or Roman numerals,
// and decimal for every other format. ok is false for a Roman numeral
// above maxRoman, which is not built.
func FormatNumber(v int64, f string) (s string, ok bool) {
	switch {
	case f == "decimalZero" && v < 10:
		return "0" + strconv.FormatInt(v, 10), true
	case f == "lowerLetter":
		return alpha(v), true
	case f == "upperLetter":
		return strings.ToUpper(alpha(v)), true
	case (f == "lowerRoman" || f == "upperRoman") && v > maxRoman:
		return "", false
	case f == "lowerRoman":
		return roman(v), true
	case f == "upperRoman":
		return strings.ToUpper(roman(v)), true
	}
	return strconv.FormatInt(v, 10), true
}

// maxRoman is the largest number shown as a Roman numeral: a numeral has
// an m for every thousand, so its length follows the number, which a
// document states in a few digits.
const maxRoman = 32_767

// alpha is spreadsheet-style letters: 1 a, 26 z, 27 aa.
func alpha(v int64) string {
	if v <= 0 {
		return strconv.FormatInt(v, 10)
	}
	var out []byte
	for v > 0 {
		v--
		out = append(out, byte('a'+v%26))
		v /= 26
	}
	for i, j := 0, len(out)-1; i < j; i, j = i+1, j-1 {
		out[i], out[j] = out[j], out[i]
	}
	return string(out)
}

// roman returns the lowercase Roman numeral of v, or decimal when v is not positive.
func roman(v int64) string {
	if v <= 0 {
		return strconv.FormatInt(v, 10)
	}
	table := []struct {
		n int64
		s string
	}{{1000, "m"}, {900, "cm"}, {500, "d"}, {400, "cd"}, {100, "c"}, {90, "xc"}, {50, "l"}, {40, "xl"}, {10, "x"}, {9, "ix"}, {5, "v"}, {4, "iv"}, {1, "i"}}
	var b strings.Builder
	for _, e := range table {
		for v >= e.n {
			b.WriteString(e.s)
			v -= e.n
		}
	}
	return b.String()
}

// ListInfo is a numbered paragraph's list membership.
type ListInfo struct {
	Continuation bool // a continuation paragraph: no item of its own
	ID           string
	Level        uint32
	Format       string
	Value        int64
	Start        int64
	Continued    bool // the count does not start at Start here
	// LevelText is the level's number text as stored (w:lvlText),
	// HasLevelText whether one is stored.
	LevelText    string
	HasLevelText bool
}

// MarkerUnknown reports whether the item's marker is not derived: its
// level text is one LevelTextFault refuses (ruling B26). read leaves
// its data-marker out rather than show a guess.
func (l ListInfo) MarkerUnknown() bool {
	return l.HasLevelText && markerUnknown(l.Format, l.LevelText, l.Level)
}

type listKey struct {
	id    string
	level uint32
}

// ListInfo returns the list membership of every numbered story paragraph
// under scope as view v counts them. Unlike the markers, counters here run
// per (numId, level).
func (t *Numbering) ListInfo(scope *tree.Node, v View) map[*tree.Node]ListInfo {
	if scope == nil {
		return map[*tree.Node]ListInfo{}
	}
	return t.InfoOf(ParagraphsIn(scope), v)
}

// InfoOf is ListInfo of one story's paragraphs, given in order.
func (t *Numbering) InfoOf(paras []Paragraph, v View) map[*tree.Node]ListInfo {
	out := map[*tree.Node]ListInfo{}
	counters := map[listKey]int64{}
	for _, para := range paras {
		p := para.Node
		if SettledAway(p, v) {
			continue
		}
		id, level, ok := t.paragraphNumbering(p, v)
		if !ok {
			continue
		}
		d := t.effectiveLevel(id, level)
		if d == nil {
			continue
		}
		_, _, cont := continuationMembership(p)
		if !cont {
			// level+1 wraps like docxdriver's release build.
			for deeper := level + 1; deeper < 9; deeper++ {
				dd := t.effectiveLevel(id, deeper)
				if dd == nil || !dd.hasRst || dd.restart == level+1 {
					delete(counters, listKey{id, deeper})
				}
			}
		}
		k := listKey{id, level}
		start := t.effectiveStart(id, level)
		count, ok := counters[k]
		if !ok {
			count = start - 1
		}
		if !cont {
			count++
		}
		counters[k] = count
		out[p] = ListInfo{
			Continuation: cont, ID: id, Level: level, Format: d.fmt,
			Value: count, Start: start, Continued: count != start,
			LevelText: d.text, HasLevelText: d.hasText,
		}
	}
	return out
}
