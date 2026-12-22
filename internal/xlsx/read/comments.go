package read

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// CommentsResult is `xlsx read <file> --kind comments`: every comment
// of the workbook's worksheets (or of --sheet's), in tab order and, per
// sheet, in the comments part's order, then the threaded comments no
// legacy comment stands for.
type CommentsResult struct {
	Base     string         `json:"base"`
	Comments []CommentEntry `json:"comments"`
	Notes    []model.Note   `json:"notes"`
}

// CommentEntry is one comment, in the form comment.add takes back: at,
// text, author.
type CommentEntry struct {
	// At is the cell, sheet-qualified ("Budget!B2").
	At string `json:"at"`
	// Author is the comment's author as the authors list stores it (a
	// threaded comment's: its person's displayName); left out when the
	// comment's authorId (personId) names none, with a note.
	Author string `json:"author,omitempty"`
	// Text is the comment's plain text: its runs joined, formatting
	// left out (a threaded comment's: its first comment's text).
	Text string `json:"text"`
	// Threaded is true for a threaded comment (Excel 365's comments,
	// which the tool does not write); Replies are its replies, in order.
	Threaded bool         `json:"threaded,omitempty"`
	Replies  []ReplyEntry `json:"replies,omitempty"`
}

// ReplyEntry is one reply of a threaded comment.
type ReplyEntry struct {
	Author string `json:"author,omitempty"`
	Text   string `json:"text"`
}

// Comments is `xlsx read <file> --kind comments [--sheet sheet:Name]`.
//
//   - Every worksheet (or the one sheetName names, ignoring case; an
//     unknown one is not_found at --sheet) in tab order: its comments
//     relationship's part (sheet.ReadComments), each comment whose ref
//     is one cell (others are left out with a NoteComment note), its
//     author from authorId (left out with a note when out of range).
//   - Threaded comments (the sheet's relationships whose type ends in
//     /threadedComment, sheet.ReadThreaded; authors from the workbook's
//     persons part): a legacy comment on a cell with a threaded
//     comment is shown as the thread (threaded, the first comment's text
//     and author, replies); a thread with no legacy comment is listed
//     after the sheet's comments.
//   - A part that is missing or cannot be read is left out with a
//     NotePart note at it (contract section 10).
//
// Errors: openBook's invalid_document cases and a safety-limit trip.
func Comments(input []byte, sheetName string, opt Options) (*CommentsResult, error) {
	b, err := openBook(input, opt)
	if err != nil {
		return nil, err
	}
	defer b.Close()
	return b.comments(sheetName)
}

// comments is Comments of the open book.
func (b *Book) comments(sheetName string) (*CommentsResult, error) {
	if sheetName != "" {
		if _, ok := b.Sheet(sheetName); !ok {
			return nil, notFound("--sheet", "sheet "+sheetName)
		}
	}
	res := &CommentsResult{Base: b.Base, Comments: []CommentEntry{}}
	var persons map[string]string
	personsDone := false
	for i := range b.Sheets {
		sh := &b.Sheets[i]
		if sheetName != "" && !strings.EqualFold(sh.Name, sheetName) {
			continue
		}
		if sh.Kind != Worksheet {
			continue
		}
		rels, err := b.pkg.Rels(sh.Part)
		if err != nil {
			b.recordLimit(err)
			b.Notes.Add(model.NotePart, sh.Part, "the sheet's relationships cannot be read; its comments are left out")
			continue
		}
		threads, hasThreads := b.threads(rels)
		if hasThreads && !personsDone {
			persons, personsDone = b.persons(), true
		}
		legacy := map[[2]int]bool{}
		for _, r := range rels.All() {
			if r.External() || !ctypes.Is(r.Type, ctypes.RelComments) {
				continue
			}
			part, ok := b.smallText(rels, r)
			if !ok {
				continue
			}
			list, err := sheet.ReadComments(part.text)
			if err != nil {
				b.Notes.Add(model.NotePart, part.name, "the comments part cannot be read; its comments are left out")
				continue
			}
			for _, c := range list.Comments {
				if !c.CellOK {
					b.Notes.Add(model.NoteComment, model.SheetID(sh.Name), "a comment whose ref is not one cell is left out")
					continue
				}
				at := model.Cell(sh.Name, c.Row, c.Col)
				cell := [2]int{c.Row, c.Col}
				legacy[cell] = true
				if t, ok := threads.by[cell]; ok {
					res.Comments = append(res.Comments, b.threadEntry(at, t, persons))
					continue
				}
				e := CommentEntry{At: at, Text: c.Text}
				if c.AuthorOK && c.AuthorID < len(list.Authors) {
					e.Author = list.Authors[c.AuthorID]
				} else {
					b.Notes.Add(model.NoteComment, at, "the comment's authorId names no author; author is left out")
				}
				res.Comments = append(res.Comments, e)
			}
		}
		for _, t := range threads.order {
			if !legacy[t] {
				res.Comments = append(res.Comments, b.threadEntry(model.Cell(sh.Name, t[0], t[1]), threads.by[t], persons))
			}
		}
	}
	res.Notes = b.Notes.List()
	if err := b.Err(); err != nil {
		return nil, invalidDocument("the workbook exceeds a safety limit", err)
	}
	return res, nil
}

// smallPart is a small part's name and text.
type smallPart struct{ name, text string }

// smallText returns the text of relationship r's target part; false,
// with a NotePart note, when it is missing or cannot be read.
func (b *Book) smallText(rels *opc.Rels, r opc.Relationship) (smallPart, bool) {
	name, err := rels.TargetPart(r)
	if err != nil {
		return smallPart{}, false
	}
	if !b.pkg.Has(name) {
		b.Notes.Add(model.NotePart, name, "the part is missing")
		return smallPart{}, false
	}
	pt, err := b.pkg.Part(name)
	if err != nil {
		return smallPart{}, false
	}
	data, err := pt.Bytes()
	if err != nil {
		b.recordLimit(err)
		b.Notes.Add(model.NotePart, name, "the part cannot be read")
		return smallPart{}, false
	}
	return smallPart{name, string(data)}, true
}

// threadMap is a sheet's threads by cell (each the thread's comments,
// the first comment then its replies, in document order), with the
// cells in the order their first comments come.
type threadMap struct {
	by    map[[2]int][]sheet.ThreadedComment
	order [][2]int
}

// threads reads the sheet's threaded comments parts; the bool is
// whether it has one that reads.
func (b *Book) threads(rels *opc.Rels) (*threadMap, bool) {
	tm := &threadMap{by: map[[2]int][]sheet.ThreadedComment{}}
	found := false
	for _, r := range rels.All() {
		if r.External() || !strings.HasSuffix(r.Type, "/threadedComment") {
			continue
		}
		part, ok := b.smallText(rels, r)
		if !ok {
			continue
		}
		list, err := sheet.ReadThreaded(part.text)
		if err != nil {
			b.Notes.Add(model.NotePart, part.name, "the threaded comments part cannot be read; its comments are shown as their legacy notes")
			continue
		}
		found = true
		for _, c := range list {
			if !c.CellOK {
				continue
			}
			cell := [2]int{c.Row, c.Col}
			if _, ok := tm.by[cell]; !ok {
				tm.order = append(tm.order, cell)
			}
			tm.by[cell] = append(tm.by[cell], c)
		}
	}
	return tm, found
}

// threadEntry is the entry of the thread list on cell at: the first
// comment without a parentId (else the first), its text and author,
// and the others as replies.
func (b *Book) threadEntry(at string, list []sheet.ThreadedComment, persons map[string]string) CommentEntry {
	root := 0
	for k, c := range list {
		if c.ParentID == "" {
			root = k
			break
		}
	}
	e := CommentEntry{At: at, Text: list[root].Text, Threaded: true, Author: persons[list[root].PersonID]}
	for k, c := range list {
		if k != root {
			e.Replies = append(e.Replies, ReplyEntry{Author: persons[c.PersonID], Text: c.Text})
		}
	}
	return e
}

// persons reads the workbook's persons part (its relationship whose
// type is ctypes.RelPerson): person ids to display names; nil, with a
// note, when it is missing or cannot be read.
func (b *Book) persons() map[string]string {
	for _, r := range b.rels.All() {
		if r.External() || !ctypes.Is(r.Type, ctypes.RelPerson) {
			continue
		}
		part, ok := b.smallText(b.rels, r)
		if !ok {
			return nil
		}
		m, err := sheet.ReadPersons(part.text)
		if err != nil {
			b.Notes.Add(model.NotePart, part.name, "the persons part cannot be read; threaded comments' authors are left out")
			return nil
		}
		return m
	}
	return nil
}
