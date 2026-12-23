package read

import (
	"slices"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// propChanges are the property-change record elements and the marks of
// inserted, deleted and merged cells.
var propChanges = []string{
	"rPrChange", "pPrChange", "sectPrChange", "tblPrChange", "trPrChange",
	"tcPrChange", "tblGridChange", "numberingChange", "tblPrExChange",
	"cellIns", "cellDel", "cellMerge",
}

// revisionKind is the kind name of a revision element by its local name,
// and false for other elements.
func revisionKind(n *tree.Node) (string, bool) {
	if !model.IsElement(n) {
		return "", false
	}
	l := n.Local()
	if l == "ins" || l == "del" || l == "moveFrom" || l == "moveTo" || slices.Contains(propChanges, l) {
		return l, true
	}
	return "", false
}

// revisionEntry is one listed revision: its attributes, its paragraph's
// part-local index, locator and text, and (not printed) the revision
// element and its paragraph (nil for one that belongs to no paragraph).
type revisionEntry struct {
	id, kind, author, date string
	paragraph              int
	locator, text          string
	node, para             *tree.Node
}

// entryFor returns a revision entry from node n's revision attributes;
// para is the paragraph holding n, nil for a change of a table or section.
func entryFor(n, para *tree.Node, kind string, paragraph int, locator, text string) revisionEntry {
	return revisionEntry{
		id: model.AttrOr(n, "id"), kind: kind, author: model.AttrOr(n, "author"),
		date: model.AttrOr(n, "date"), paragraph: paragraph, locator: locator, text: text,
		node: n, para: para,
	}
}

// collectRevisions lists the tracked changes of the story paragraphs
// under container: content wrappers (with their all-view span and text),
// paragraph-mark insertions and deletions, property changes, then table
// row insertions and deletions, then the other changes of tables and
// sections (revise.StructureRevisions): the elements and the order of
// revise.Revisions.
func collectRevisions(container *tree.Node) []revisionEntry {
	var out []revisionEntry
	boxes := model.FindTextBoxes(container)
	for _, p := range revise.Paragraphs(container, boxes) {
		segs := model.BuildSegments(p.Node)
		loc := func(a, b int) string {
			return "p" + strconv.Itoa(p.Index) + ":" + strconv.Itoa(a) + "-" + strconv.Itoa(b)
		}
		wrappers := revise.Own(p.Node, boxes, func(n *tree.Node) bool {
			return (model.IsRevIns(n) || model.IsRevDel(n)) && !model.InsidePPr(n, p.Node)
		})
		for _, w := range wrappers {
			start, end, seen := 0, 0, false
			var text strings.Builder
			for _, s := range segs {
				if !model.Within(s.Leaf, w) {
					continue
				}
				if !seen {
					start, end, seen = s.Start, s.End, true
				} else {
					start, end = min(start, s.Start), max(end, s.End)
				}
				text.WriteString(s.Text)
			}
			fallback := "del"
			if model.IsRevIns(w) {
				fallback = "ins"
			}
			kind, ok := revisionKind(w)
			if !ok {
				kind = fallback
			}
			out = append(out, entryFor(w, p.Node, kind, p.Index, loc(start, end), text.String()))
		}
		for _, m := range []*tree.Node{model.ParagraphMarkIns(p.Node), model.ParagraphMarkDel(p.Node)} {
			if m == nil {
				continue
			}
			kind, ok := revisionKind(m)
			if !ok {
				kind = "ins"
			}
			n := utf8.RuneCountInString(model.AllText(segs))
			out = append(out, entryFor(m, p.Node, kind, p.Index, loc(n, n), ""))
		}
		props := revise.Own(p.Node, boxes, func(n *tree.Node) bool {
			k, ok := revisionKind(n)
			return ok && strings.HasSuffix(k, "Change") && k != "tblPrExChange"
		})
		for _, n := range props {
			kind, _ := revisionKind(n)
			out = append(out, entryFor(n, p.Node, kind, p.Index, loc(0, 0), ""))
		}
		if m := revise.NumberingMark(p.Node); m != nil {
			out = append(out, entryFor(m, p.Node, m.Local(), p.Index, "numbering", ""))
		}
	}
	rows := revise.Shown(container, boxes, func(n *tree.Node) bool { return model.IsW(n, "tr") })
	for _, row := range rows {
		for _, m := range model.RowRevisions(row) {
			out = append(out, entryFor(m, nil, m.Local(), 0, "row", ""))
		}
	}
	for _, n := range revise.StructureRevisions(container, boxes) {
		out = append(out, entryFor(n, nil, n.Local(), 0, structureLocators[n.Local()], ""))
	}
	return out
}

// structureLocators are the locators of the changes that belong to no
// paragraph: what each changes.
var structureLocators = map[string]string{
	"tblPrChange": "table", "tblGridChange": "table", "tblPrExChange": "row", "trPrChange": "row",
	"tcPrChange": "cell", "cellIns": "cell", "cellDel": "cell", "cellMerge": "cell", "sectPrChange": "section",
}

// structureAddress returns the address of what a change of a body table,
// row, cell or section applies to (tables: view.TablePositions, made when
// first asked for), and "" for another change, or for a table outside the
// body or a row or cell in a content control, which have none.
func structureAddress(st *model.Document) func(*tree.Node) string {
	var tables map[*tree.Node]string
	return func(rev *tree.Node) string {
		if model.IsW(rev, "sectPrChange") {
			sect := rev.Parent()
			if p := boundaryParagraph(sect); p != nil {
				if a, ok := st.ParaIDs().IDs[p]; ok {
					return "section:" + a.ID
				}
			}
			if sect != nil && model.IsW(sect.Parent(), "body") {
				return "section:final"
			}
			return ""
		}
		if _, ok := structureLocators[rev.Local()]; !ok && (rev.Parent() == nil || !model.IsW(rev.Parent(), "trPr")) {
			return ""
		}
		if tables == nil {
			tables = view.TablePositions(st.XML)
		}
		// The change is in the properties of what it applies to.
		if p := rev.Parent(); p != nil {
			return tables[p.Parent()]
		}
		return ""
	}
}

// listRevisions is the revisions read kind: the body's tracked changes,
// then those of every header and footer part the sections use
// (view.ChromePartNames, the order the markup and the revision address
// resolver use), then those of the footnotes and endnotes read shows
// (view.NotesShown), each with its part and, for a note's, the address
// read shows it under (paragraph). Each is listed under the number read's
// markup shows (ruling B46): its stored id, with "~k" for the kth entry
// with that id. The notes are rendered only when a notes part holds a
// revision element, so a document without note revisions lists exactly
// what it listed before. A change of a body table, row, cell or section
// has the address of what it changed (at, structureAddress), one in a text
// box the address of its paragraph there (paragraph, boxAddress).
func listRevisions(st *model.Document, opt Options) (Object, error) {
	pkg, x := st.Pkg, st.XML
	revisions := []any{}
	address := structureAddress(st)
	boxed := boxAddress(st)
	var number func(*tree.Node) string
	add := func(entries []revisionEntry, part string, where func(revisionEntry) string) {
		for _, e := range entries {
			o := Object{
				"id": "revision:" + number(e.node), "kind": e.kind, "author": e.author, "date": e.date,
				"paragraph_index": e.paragraph, "locator": e.locator, "text": e.text,
			}
			if part != "" {
				o["part"] = part
			} else if at := address(e.node); at != "" {
				o["at"] = at
			}
			if where != nil {
				if p := where(e); p != "" {
					o["paragraph"] = p
				}
			} else if p := boxed(e.para); p != "" {
				o["paragraph"] = p
			}
			revisions = append(revisions, o)
		}
	}
	var shown *view.ShownNotes
	if notesHaveRevisions(pkg) {
		var err error
		if shown, err = view.NotesShownOf(st, view.Options{Equation: opt.Equation, SectionInventory: true}); err != nil {
			return nil, mathErr(err)
		}
		number = shown.Number
	} else {
		number = view.StoryRevisionNumbers(pkg, x).Of
	}
	if b := x.Body(); b != nil {
		add(collectRevisions(b), "", nil)
	}
	for _, name := range view.ChromePartNames(pkg, x) {
		px, ok := pkg.Part(name)
		if !ok || px.Root() == nil {
			continue
		}
		add(collectRevisions(px.Root()), name, nil)
	}
	if shown == nil {
		return Object{"revisions": revisions}, nil
	}
	ids := map[*tree.Node]string{}
	for _, p := range view.StoryParagraphs(st) {
		ids[p.Node] = p.ID
	}
	refs := noteReferenceParagraphs(st)
	for _, name := range []string{footnotesPart, endnotesPart} {
		px, ok := pkg.Part(name)
		if !ok || px.Root() == nil {
			continue
		}
		var kept []revisionEntry
		for _, e := range collectRevisions(px.Root()) {
			if shown.Holds(e.node) {
				kept = append(kept, e)
			}
		}
		add(kept, name, func(e revisionEntry) string { return noteRevisionLocation(ids, refs, e.node, e.para) })
	}
	return Object{"revisions": revisions}, nil
}

// boxAddress returns the address of a paragraph in a text box of the
// body, a header or a footer, and "" for another: paragraph_index names
// the paragraph holding the box.
func boxAddress(st *model.Document) func(*tree.Node) string {
	var story map[*tree.Node]string
	return func(p *tree.Node) string {
		a := p
		for a != nil && !model.IsW(a, "txbxContent") {
			a = a.Parent()
		}
		if a == nil {
			return ""
		}
		if id, ok := st.ParaIDs().IDs[p]; ok {
			return id.ID
		}
		if story == nil {
			story = map[*tree.Node]string{}
			for _, s := range view.StoryParagraphs(st) {
				story[s.Node] = s.ID
			}
		}
		return story[p]
	}
}

// noteRevisionLocation returns the address read shows a note paragraph
// under (ruling B38): its own address when it has one (ids, from
// view.StoryParagraphs), else that of the body paragraph holding the
// first reference to the note holding rev (refs,
// noteReferenceParagraphs), "" when neither exists.
func noteRevisionLocation(ids map[*tree.Node]string, refs map[string]string, rev, paragraph *tree.Node) string {
	if id, ok := ids[paragraph]; ok && paragraph != nil {
		return id
	}
	for n := rev; n != nil; n = n.Parent() {
		if model.IsW(n, "footnote") || model.IsW(n, "endnote") {
			return refs[n.Local()+"\x00"+model.AttrOr(n, "id")]
		}
	}
	return ""
}

// noteReferenceParagraphs maps each note a body reference names ("footnote"
// or "endnote", a NUL and the note id) to the address of the body
// paragraph holding its first reference in document order, in one walk
// of the main document.
func noteReferenceParagraphs(st *model.Document) map[string]string {
	out := map[string]string{}
	body := st.XML.Body()
	if body == nil {
		return out
	}
	addrs := st.ParaIDs().IDs
	body.Walk(func(n *tree.Node) bool {
		kind := ""
		switch {
		case model.IsW(n, "footnoteReference"):
			kind = "footnote"
		case model.IsW(n, "endnoteReference"):
			kind = "endnote"
		default:
			return true
		}
		key := kind + "\x00" + model.AttrOr(n, "id")
		if _, seen := out[key]; seen {
			return true
		}
		for p := n.Parent(); p != nil; p = p.Parent() {
			if model.IsW(p, "p") {
				if a, ok := addrs[p]; ok {
					out[key] = a.ID
				}
				break
			}
		}
		return true
	})
	return out
}

// notesHaveRevisions reports whether the footnotes or endnotes part
// holds a revision element (revisionKind), without rendering.
func notesHaveRevisions(pkg *model.Package) bool {
	for _, name := range []string{footnotesPart, endnotesPart} {
		px, ok := pkg.Part(name)
		if !ok || px.Root() == nil {
			continue
		}
		found := false
		px.Root().Walk(func(n *tree.Node) bool {
			if _, ok := revisionKind(n); ok {
				found = true
			}
			return !found
		})
		if found {
			return true
		}
	}
	return false
}
