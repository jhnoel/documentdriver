package sheet

import (
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// A sheet's legacy comments (notes): the comments part a worksheet's
// comments relationship targets (CT_Comments: authors, commentList,
// extLst), as Excel writes it (corpus: closedxml CommentAndButton.xlsx,
// apache-poi 45544.xlsx and 64759.xlsx). The part is small; it is read
// with one scan and edited by byte spans.

// Comment is one <comment> of a comments part's commentList.
type Comment struct {
	// Ref is comment@ref as stored; Row and Col are it parsed as one
	// cell (1-based), CellOK whether it parsed.
	Ref      string
	Row, Col int
	CellOK   bool
	// AuthorID is comment@authorId; AuthorOK whether it is a decimal
	// index into the authors list.
	AuthorID int
	AuthorOK bool
	// Text is the plain text of the comment's <text> (CT_Rst): its <t>,
	// or the <t> of each <r> run joined, with phonetic runs and run
	// properties left out and _xHHHH_ escapes decoded.
	Text string
	// Start and End are the element's byte span in the part.
	Start, End int
}

// CommentsPart is a comments part read by ReadComments. Offsets are
// into the part's text.
type CommentsPart struct {
	// Prefix is the main namespace's prefix on the root ("" for the
	// default namespace), with its colon ("x:").
	Prefix string
	// Authors are the <author> texts, in order (an authorId indexes
	// them), and AuthorSpans their elements' byte spans.
	Authors     []string
	AuthorSpans [][2]int
	// AuthorsAt is where a new <author> goes: the start of </authors>,
	// or, for a self-closing <authors/>, its span (AuthorsEmpty), which
	// an edit replaces whole.
	AuthorsAt, AuthorsEnd int
	AuthorsEmpty          bool
	// ListAt, ListEnd and ListEmpty are commentList's, likewise.
	ListAt, ListEnd int
	ListEmpty       bool
	// Comments are the commentList's comments in document order.
	Comments []Comment
}

// Find returns the index of the comment on cell (row, col), or -1. A
// comment whose ref does not parse is never found.
func (p *CommentsPart) Find(row, col int) int {
	for i, c := range p.Comments {
		if c.CellOK && c.Row == row && c.Col == col {
			return i
		}
	}
	return -1
}

// ReadComments reads xml, a comments part. Errors: xml that is not
// well-formed, a root other than a main-namespace comments element, no
// authors or commentList child, or two of either: the part cannot be
// edited safely (a reader notes it and leaves its comments out).
func ReadComments(xml string) (CommentsPart, error) {
	v := &commentsVisitor{authorsAt: -1, listAt: -1}
	if err := tree.ScanString(xml, v); err != nil {
		return CommentsPart{}, err
	}
	if v.err != nil {
		return CommentsPart{}, v.err
	}
	if !v.root {
		return CommentsPart{}, errors.New("sheet: the comments part has no comments root")
	}
	if v.authorsAt < 0 || v.listAt < 0 {
		return CommentsPart{}, errors.New("sheet: the comments part lacks authors or commentList")
	}
	v.part.AuthorsAt, v.part.ListAt = v.authorsAt, v.listAt
	return v.part, nil
}

// commentsVisitor is ReadComments' scan: the root at depth 1, authors
// and commentList at 2, author and comment at 3, text at 4, its t and r
// at 5 and r's t at 6.
type commentsVisitor struct {
	ns                tree.NSStack
	stack             []frame
	root              bool
	authorsAt, listAt int
	part              CommentsPart
	cur               Comment
	inText, inT       bool
	text              strings.Builder
	author            bool
	err               error
}

// Start records the root, the two lists and each author and comment.
func (v *commentsVisitor) Start(n *tree.Node) error {
	v.ns.Push(n)
	local := n.Local()
	main := sml.IsMain(v.ns.Space(n))
	v.stack = append(v.stack, frame{local: local, main: main})
	d := len(v.stack)
	parent := ""
	if d >= 2 {
		parent = v.stack[d-2].local
	}
	switch {
	case !main:
		// Another namespace (extLst content, markup compatibility): not
		// a comment.
	case d == 1:
		if local != "comments" {
			v.err = fmt.Errorf("sheet: %s is not a comments root", local)
		}
		v.root = true
		if p := n.Prefix(); p != "" {
			v.part.Prefix = p + ":"
		}
	case d == 2 && local == "authors":
		if v.authorsAt >= 0 {
			v.err = errors.New("sheet: two authors elements")
		}
		v.authorsAt = 0
	case d == 2 && local == "commentList":
		if v.listAt >= 0 {
			v.err = errors.New("sheet: two commentList elements")
		}
		v.listAt = 0
	case d == 3 && parent == "authors" && local == "author":
		v.author, v.inT = true, true
		v.text.Reset()
	case d == 3 && parent == "commentList" && local == "comment":
		v.cur = Comment{}
		v.cur.Ref, _ = n.Attr("ref")
		if c, ok := formula.ParseCell(v.cur.Ref); ok {
			v.cur.Row, v.cur.Col, v.cur.CellOK = c.Row, c.Col, true
		}
		if s, ok := n.Attr("authorId"); ok {
			if id, err := strconv.Atoi(s); err == nil && id >= 0 && strconv.Itoa(id) == s {
				v.cur.AuthorID, v.cur.AuthorOK = id, true
			}
		}
		v.text.Reset()
	case d == 4 && parent == "comment" && local == "text":
		v.inText = true
	case v.inText && local == "t" && (d == 5 || d == 6 && parent == "r"):
		v.inT = true
	}
	return nil
}

// End closes an author or a comment and records its span.
func (v *commentsVisitor) End(n *tree.Node) error {
	d := len(v.stack)
	f := v.stack[d-1]
	v.stack = v.stack[:d-1]
	v.ns.Pop()
	if !f.main {
		return nil
	}
	switch {
	case d == 2 && (f.local == "authors" || f.local == "commentList"):
		start, end, _ := n.Span()
		et := n.EndTag()
		at, empty := end-len(et), et == nil
		if empty {
			at = start
		}
		if f.local == "authors" {
			v.authorsAt, v.part.AuthorsEnd, v.part.AuthorsEmpty = at, end, empty
		} else {
			v.listAt, v.part.ListEnd, v.part.ListEmpty = at, end, empty
		}
	case d == 3 && v.author:
		v.author, v.inT = false, false
		start, end, _ := n.Span()
		v.part.Authors = append(v.part.Authors, sml.UnescapeX(v.text.String()))
		v.part.AuthorSpans = append(v.part.AuthorSpans, [2]int{start, end})
	case d == 3 && f.local == "comment":
		v.cur.Start, v.cur.End, _ = n.Span()
		v.cur.Text = sml.UnescapeX(v.text.String())
		v.part.Comments = append(v.part.Comments, v.cur)
	case d == 4 && f.local == "text":
		v.inText = false
	case f.local == "t" && v.inText:
		v.inT = false
	}
	return nil
}

// Leaf appends the text of a t (or of an author).
func (v *commentsVisitor) Leaf(n *tree.Node) error {
	if v.inT && isText(n) {
		v.text.WriteString(n.Data())
	}
	return nil
}

// ThreadedComment is one <threadedComment> of a threaded comments part
// (the 2018 threadedcomments namespace; corpus: apache-poi 64759.xlsx,
// libreoffice-core threadedComment.xlsx).
type ThreadedComment struct {
	// Ref is threadedComment@ref; Row, Col and CellOK as Comment's.
	Ref      string
	Row, Col int
	CellOK   bool
	// ID, ParentID and PersonID are the attributes ("" when absent):
	// a reply has a parentId.
	ID, ParentID, PersonID string
	// Text is the text element's character data.
	Text string
}

// ReadThreaded reads xml, a threaded comments part: its
// threadedComment elements (any namespace: the part's own) in document
// order. Errors: xml that is not well-formed or whose root is not
// ThreadedComments.
func ReadThreaded(xml string) ([]ThreadedComment, error) {
	v := &threadedVisitor{}
	if err := tree.ScanString(xml, v); err != nil {
		return nil, err
	}
	if v.err != nil {
		return nil, v.err
	}
	return v.list, nil
}

// threadedVisitor is ReadThreaded's scan: the root at depth 1, each
// threadedComment at 2 and its text at 3.
type threadedVisitor struct {
	depth int
	cur   ThreadedComment
	inT   bool
	text  strings.Builder
	list  []ThreadedComment
	err   error
}

// Start reads a threadedComment's attributes.
func (v *threadedVisitor) Start(n *tree.Node) error {
	v.depth++
	switch {
	case v.depth == 1 && n.Local() != "ThreadedComments":
		v.err = fmt.Errorf("sheet: %s is not a threaded comments root", n.Local())
	case v.depth == 2 && n.Local() == "threadedComment":
		v.cur = ThreadedComment{}
		v.cur.Ref, _ = n.Attr("ref")
		if c, ok := formula.ParseCell(v.cur.Ref); ok {
			v.cur.Row, v.cur.Col, v.cur.CellOK = c.Row, c.Col, true
		}
		v.cur.ID, _ = n.Attr("id")
		v.cur.ParentID, _ = n.Attr("parentId")
		v.cur.PersonID, _ = n.Attr("personId")
		v.text.Reset()
	case v.depth == 3 && n.Local() == "text":
		v.inT = true
	}
	return nil
}

// End closes a threadedComment.
func (v *threadedVisitor) End(n *tree.Node) error {
	switch {
	case v.depth == 2 && n.Local() == "threadedComment":
		v.cur.Text = v.text.String()
		v.list = append(v.list, v.cur)
	case v.depth == 3:
		v.inT = false
	}
	v.depth--
	return nil
}

// Leaf appends a threaded comment's text.
func (v *threadedVisitor) Leaf(n *tree.Node) error {
	if v.inT && isText(n) {
		v.text.WriteString(n.Data())
	}
	return nil
}

// ReadPersons reads xml, a persons part (personList of person
// elements): each person's id and displayName. Errors: xml that is not
// well-formed or whose root is not personList.
func ReadPersons(xml string) (map[string]string, error) {
	out := map[string]string{}
	depth := 0
	var err error
	v := visitFuncs{
		start: func(n *tree.Node) {
			depth++
			switch {
			case depth == 1 && n.Local() != "personList":
				err = fmt.Errorf("sheet: %s is not a personList root", n.Local())
			case depth == 2 && n.Local() == "person":
				id, ok := n.Attr("id")
				name, okName := n.Attr("displayName")
				if ok && okName {
					out[id] = name
				}
			}
		},
		end: func() { depth-- },
	}
	if e := tree.ScanString(xml, v); e != nil {
		return nil, e
	}
	if err != nil {
		return nil, err
	}
	return out, nil
}

// visitFuncs is a tree.Visitor of two functions, for scans that need
// only start tags and depth.
type visitFuncs struct {
	start func(*tree.Node)
	end   func()
}

// Start calls start.
func (v visitFuncs) Start(n *tree.Node) error { v.start(n); return nil }

// End calls end.
func (v visitFuncs) End(*tree.Node) error { v.end(); return nil }

// Leaf ignores text.
func (visitFuncs) Leaf(*tree.Node) error { return nil }
