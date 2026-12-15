package build

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Joined lists (ruling B21). In a document that exists, a story's html
// (header.set, footer.set) names with data-list the list read shows
// under that number: a list whose data-list is a w:numId the numbering
// part defines joins it, and makes no definition. It must say what read
// shows for it: its level is one the definition has, and its format,
// data-level-text and start are the level's format, its level text and
// the number the list continues with there, as read counts the story
// once it is written. A list that says otherwise is refused at the
// attribute: changing a list's definition is list.set's job. The
// definitions are the numbering part as it stands (model.Numbering), so
// an earlier op of the plan that changed one is seen.
//
// The counting is read's own (model.Numbering.ListInfo) over the story's
// list paragraphs as they will be written, so a list sent back as read
// showed it is accepted exactly when read would show it again.

// Join takes paras, the list paragraphs of one story's html in document
// order, against numbering, the document's numbering. Every list whose
// data-list names a defined list joins it (Apply then gives its
// paragraphs that w:numId, or nothing when the paragraph's style gives
// it that membership already, as a style read shows on a list item
// can); the others are returned, in order, for Plan. A joining list
// that differs from what read shows is an AttributeError.
func (l *Lists) Join(paras []html.ParaAttrs, numbering *model.Numbering) ([]html.ListAttrs, error) {
	story := make([]html.ListAttrs, 0, len(paras))
	for _, p := range paras {
		story = append(story, p.List.V)
	}
	defined, err := definedLists(story, numbering)
	if err != nil {
		return nil, err
	}
	var rest, joined []html.ListAttrs
	for _, a := range story {
		if a.Key.OK && defined[a.Key.V] {
			joined = append(joined, a)
			continue
		}
		rest = append(rest, a)
	}
	if len(joined) == 0 {
		return rest, nil
	}
	infos, err := listInfos(joined, numbering)
	if err != nil {
		return nil, err
	}
	seen := map[uint32]bool{}
	for i, a := range joined {
		if seen[a.ID] {
			continue
		}
		seen[a.ID] = true
		if err := checkJoin(a, infos[i]); err != nil {
			return nil, err
		}
	}
	l.join = map[string]bool{}
	for _, a := range joined {
		l.join[a.Key.V] = true
	}
	if l.styled, err = styleLists(paras, l.join, numbering); err != nil {
		return nil, err
	}
	return rest, nil
}

// checkJoin checks list a, which joins the defined list its data-list
// names, against info, what read shows for its first paragraph (ok
// false: the definition has no level a.Level).
func checkJoin(a html.ListAttrs, info joinInfo) error {
	refuse := func(attr, format string, args ...any) error {
		return &AttributeError{Attr: attr, Msg: fmt.Sprintf(format, args...) + "; a list sent back joins the list of its data-list as read shows it, and list.set changes a list's levels"}
	}
	switch {
	case !info.ok:
		return refuse("data-level", "%d: list %s has no level %d", a.Level, a.Key.V, a.Level)
	case info.Format != a.Format:
		return refuse(formatAttr(a.Format), "list %s is %s at level %d and this list is %s", a.Key.V, info.Format, a.Level, a.Format)
	case a.LevelText.OK && !info.HasLevelText:
		return refuse("data-level-text", "%q: level %d of list %s stores no level text", a.LevelText.V, a.Level, a.Key.V)
	case a.LevelText.OK && info.LevelText != a.LevelText.V:
		return refuse("data-level-text", "%q: level %d of list %s has the level text %q", a.LevelText.V, a.Level, a.Key.V, info.LevelText)
	case a.StartSet && int64(a.Start) != info.Value:
		return refuse("start", "%d: this list continues list %s, whose next number at level %d here is %d: write start=\"%d\" or leave start out", a.Start, a.Key.V, a.Level, info.Value, info.Value)
	}
	return nil
}

// formatAttr names the attribute a list's format came from as read
// writes it: type for the formats type spells (decimal, letters,
// Roman numerals), data-format for the others (a <ul> is bullet).
func formatAttr(format string) string {
	switch format {
	case "decimal", "lowerLetter", "upperLetter", "lowerRoman", "upperRoman":
		return "type"
	}
	return "data-format"
}

// joinInfo is what read shows for a joining list's paragraph: ok false
// when its level is not defined.
type joinInfo struct {
	model.ListInfo
	ok bool
}

// definedLists returns the data-list values of story that name a list
// the numbering defines: a w:num with at least one level read can show.
func definedLists(story []html.ListAttrs, numbering *model.Numbering) (map[string]bool, error) {
	var probe []html.ListAttrs
	asked := map[string]bool{}
	for _, a := range story {
		if !a.Key.OK || asked[a.Key.V] {
			continue
		}
		asked[a.Key.V] = true
		for lv := range uint32(maxLevels) {
			probe = append(probe, html.ListAttrs{Key: a.Key, Level: lv})
		}
	}
	out := map[string]bool{}
	if len(probe) == 0 {
		return out, nil
	}
	infos, err := listInfos(probe, numbering)
	if err != nil {
		return nil, err
	}
	for i, a := range probe {
		if infos[i].ok {
			out[a.Key.V] = true
		}
	}
	return out, nil
}

// styleLists returns, for each paragraph style of the joining paragraphs
// of paras (their data-list in join), the list membership read shows for
// a paragraph of that style alone, as membershipKey spells it; a style
// that gives none is left out.
func styleLists(paras []html.ParaAttrs, join map[string]bool, numbering *model.Numbering) (map[string]string, error) {
	var styles, pPrs []string
	seen := map[string]bool{}
	for _, p := range paras {
		s := StyleOf(p)
		if s == "" || seen[s] || !p.List.V.Key.OK || !join[p.List.V.Key.V] {
			continue
		}
		seen[s] = true
		styles = append(styles, s)
		pPrs = append(pPrs, `<w:pStyle w:val="`+html.EscapeAttr(s)+`"/>`)
	}
	out := map[string]string{}
	if len(styles) == 0 {
		return out, nil
	}
	infos, err := shownLists(pPrs, numbering)
	if err != nil {
		return nil, err
	}
	for i, s := range styles {
		if infos[i].ok {
			out[s] = membershipKey(infos[i].ID, infos[i].Level)
		}
	}
	return out, nil
}

// membershipKey is a list membership, w:numId and level, as styleLists
// keys it.
func membershipKey(numID string, level uint32) string {
	return numID + "/" + strconv.FormatUint(uint64(level), 10)
}

// listInfos returns what read shows for each of paras, list paragraphs
// with a data-list, written in order as one story whose paragraphs carry
// only their w:numPr.
func listInfos(paras []html.ListAttrs, numbering *model.Numbering) ([]joinInfo, error) {
	pPrs := make([]string, len(paras))
	for i, a := range paras {
		pPrs[i] = `<w:numPr><w:ilvl w:val="` + strconv.FormatUint(uint64(a.Level), 10) + `"/><w:numId w:val="` + html.EscapeAttr(a.Key.V) + `"/></w:numPr>`
	}
	return shownLists(pPrs, numbering)
}

// shownLists returns what read shows for a story of one paragraph per
// pPrs entry, in order, each holding only that w:pPr content: read's
// own count, model.Numbering.ListInfo.
func shownLists(pPrs []string, numbering *model.Numbering) ([]joinInfo, error) {
	var b strings.Builder
	b.WriteString(`<w:hdr xmlns:w="` + model.NSW + `">`)
	for _, p := range pPrs {
		b.WriteString(`<w:p><w:pPr>` + p + `</w:pPr></w:p>`)
	}
	b.WriteString(`</w:hdr>`)
	doc, err := tree.ParseString(b.String())
	if err != nil {
		return nil, fmt.Errorf("build: a story's list paragraphs: %w", err)
	}
	ps := model.ParagraphsIn(doc.Root())
	if len(ps) != len(pPrs) {
		return nil, fmt.Errorf("build: a story's list paragraphs: %d of %d", len(ps), len(pPrs))
	}
	shown := numbering.ListInfo(doc.Root(), model.Current)
	out := make([]joinInfo, len(pPrs))
	for i, p := range ps {
		info, ok := shown[p.Node]
		out[i] = joinInfo{ListInfo: info, ok: ok}
	}
	return out, nil
}
