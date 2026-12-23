package apply

import (
	"crypto/sha256"
	"hash"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/htmlx"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// paragraphs are a document's addressed paragraphs by address, in
// order, each as the hash of what read shows of it (paragraphRead): what
// a comparison needs, not a copy of the document's text. stories are,
// by section number (data-section, read's sections index), the hash of
// what read shows of the section's headers and footers outside their
// addressed paragraphs (shownElements).
type paragraphs struct {
	sums    map[string][sha256.Size]byte
	order   []string
	stories map[int][sha256.Size]byte
}

// paragraphsByID lists the main document's paragraphs by address, then
// those of its headers, footers and notes that have one
// (view.StoryParagraphs; a comment's paragraphs are its thread's, which
// the result reports as a comment unit), each with the hash of its read
// (paragraphRead). opt is the render's (its equation converter;
// math.OMMLToLaTeX when it has none). It returns the whole-document
// render too, for the changed paragraphs' markup
// (view.AffectedMarkupOf).
func paragraphsByID(d *model.Document, opt view.Options) (paragraphs, *view.Rendered, error) {
	if opt.Equation == nil {
		opt.Equation = math.OMMLToLaTeX
	}
	opt.SectionInventory = true // as read renders it
	opt.StoriesOnce = true      // shownElements reads the others from it
	r, err := view.RenderAgent(d, view.Markup, opt)
	if err != nil {
		return paragraphs{}, nil, err
	}
	shown, stories := shownElements(r.HTML)
	ids := d.ParaIDs().IDs
	out := paragraphs{sums: map[string][sha256.Size]byte{}, stories: stories}
	add := func(id string, p *tree.Node) {
		if _, seen := out.sums[id]; seen {
			return
		}
		out.sums[id] = paragraphRead(shown, id, p)
		out.order = append(out.order, id)
	}
	for _, p := range d.XML.ShownParagraphs() {
		if id, ok := ids[p]; ok {
			add(id.ID, p)
		}
	}
	for _, p := range view.StoryParagraphs(d) {
		if !p.Comment {
			add(p.ID, p.Node)
		}
	}
	return out, r, nil
}

// paragraphRead is the hash of what read shows of the paragraph p with
// address id (rulings R1, R3): for a paragraph the markup shows, its
// hash in shown (shownElements); for one it does not (in a cell another
// covers), that of its bytes, since nothing else can tell a change of it. The two
// forms never hash alike.
func paragraphRead(shown map[string][sha256.Size]byte, id string, p *tree.Node) [sha256.Size]byte {
	if sum, ok := shown[id]; ok {
		return sum
	}
	h := sha256.New()
	h.Write([]byte("hidden\x00"))
	writeParagraphBytes(h, p)
	var sum [sha256.Size]byte
	h.Sum(sum[:0])
	return sum
}

// shownElements returns, for each paragraph of the agent markup html, by
// address, the hash of what read shows of it, and for each section (by
// its data-section number) that shows a header or footer, the hash of
// what read shows of those stories outside their addressed paragraphs.
// A paragraph's read is its element as written, after the start tags of
// the list item it is the first child element of and of that item's
// list (a list item's label and list are what read shows of its
// paragraph outside its own element), then the read of each note it
// references outside the note's addressed paragraphs (noteReads): a
// change in content with no address of its own is listed under the
// nearest address read shows it under (ruling B38), so a note paragraph
// with no stored id is judged with the paragraph holding its reference,
// and a header or footer paragraph with none with its section; the text
// boxes that follow a note, header or footer count as part of it. The
// markup is parsed once by the shared HTML front end (htmlx, Aside for
// the notes), and each piece is the markup between a node's Start and
// its End or Off. A repeated address keeps its first element. What read
// shows of a header or footer is its tag, its data-kind and the hash of
// what is in it and its text boxes, which an element standing for one
// already shown (view.SameStory) takes from that one. Markup the front
// end refuses, or a paragraph no end tag of its own closed, gives no
// entry, so it is judged by its bytes.
func shownElements(html string) (map[string][sha256.Size]byte, map[int][sha256.Size]byte) {
	out := map[string][sha256.Size]byte{}
	stories := map[int][sha256.Size]byte{}
	html = htmlx.NormalizeNewlines(html) // the string the offsets index
	root, err := htmlx.ParseHTML(html, htmlx.Options{Aside: true})
	if err != nil {
		return out, stories
	}
	notes := noteReads(html, root)
	type frame struct{ n, parent, grand *htmlx.Node }
	var buf []byte    // reused: one paragraph's read at a time
	type use struct { // a header or footer a section shows
		tag, kind string
		story     int // the index in inside
	}
	used := map[int][]use{}
	var inside [][sha256.Size]byte // by the header's or footer's number less one
	section := 0
	stack := []frame{{n: root}}
	for len(stack) > 0 {
		f := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		if f.n.Tag == "section" {
			section = 0
			if v, ok := f.n.Attr("data-section"); ok {
				if n, err := strconv.Atoi(v); err == nil {
					section = n
				}
			}
		}
		if (f.n.Tag == "header" || f.n.Tag == "footer") && section > 0 {
			kind, _ := f.n.Attr("data-kind")
			at := len(inside)
			if same, ok := f.n.Attr(view.SameStory); !ok {
				inside = append(inside, sha256.Sum256(unaddressedRead(html, f.n, notes)))
			} else if n, err := strconv.Atoi(same); err == nil {
				at = n - 1
			}
			used[section] = append(used[section], use{f.n.Tag, kind, at})
		}
		if last := len(inside) - 1; last >= 0 && f.n.Tag == "aside" && f.parent != nil && f.parent.Tag == "section" { // a text box of the header or footer before it
			inside[last] = sha256.Sum256(append(inside[last][:], unaddressedRead(html, f.n, nil)...))
		}
		if isParagraphTag(f.n.Tag) {
			if id, ok := f.n.Attr("id"); ok {
				if _, seen := out[id]; !seen && f.n.Start >= 0 && f.n.End >= 0 {
					buf = append(buf[:0], "shown\x00"...)
					if f.grand != nil && f.parent.Tag == "li" && firstElement(f.parent) == f.n && f.grand.Start >= 0 && f.parent.Start >= 0 {
						buf = append(buf, html[f.grand.Start:f.grand.Off]...)
						buf = append(buf, html[f.parent.Start:f.parent.Off]...)
					}
					buf = append(buf, html[f.n.Start:f.n.End]...)
					buf = appendNoteReads(buf, f.n, notes, false)
					out[id] = sha256.Sum256(buf)
				}
				continue // a paragraph holds no paragraph
			}
		}
		for i := len(f.n.Kids) - 1; i >= 0; i-- {
			if f.n.Kids[i].Tag != "" {
				stack = append(stack, frame{n: f.n.Kids[i], parent: f.n, grand: f.parent})
			}
		}
	}
	for n, uses := range used {
		buf = buf[:0]
		for _, u := range uses {
			buf = append(buf, u.tag+"\x00"+u.kind+"\x00"...)
			if 0 <= u.story && u.story < len(inside) {
				buf = append(buf, inside[u.story][:]...)
			}
		}
		stories[n] = sha256.Sum256(buf)
	}
	return out, stories
}

// noteReads returns, by note (noteKey), what read shows of each note
// body of the markup html (a div with data-note-body and data-note-id
// in an aside) and of the text boxes after it (asides with data-box)
// outside their addressed paragraphs (unaddressedRead, without the
// notes' own references). A body no end tag of its own
// closed is read as unknown, so any change of it is one.
func noteReads(html string, root *htmlx.Node) map[string][]byte {
	out := map[string][]byte{}
	last := "" // the note whose text boxes may follow
	stack := []*htmlx.Node{root}
	for len(stack) > 0 {
		n := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		if n.Tag == "div" {
			kind, ok1 := n.Attr("data-note-body")
			id, ok2 := n.Attr("data-note-id")
			if ok1 && ok2 {
				key := noteKey(kind, id)
				if _, seen := out[key]; !seen {
					out[key] = unaddressedRead(html, n, nil)
				}
				last = key
				continue
			}
		}
		if _, box := n.Attr("data-box"); box && n.Tag == "aside" && last != "" {
			out[last] = append(out[last], unaddressedRead(html, n, nil)...)
			continue
		}
		for i := len(n.Kids) - 1; i >= 0; i-- {
			if n.Kids[i].Tag != "" {
				stack = append(stack, n.Kids[i])
			}
		}
	}
	return out
}

// noteKey is a note's key in noteReads: its kind and id.
func noteKey(kind, id string) string { return kind + "\x00" + id }

// unaddressedRead is what read shows of element n of html outside its
// addressed paragraphs: its markup, a header's or footer's without its
// start tag, with each paragraph that has an id
// replaced by that id (the paragraph is judged under its own address),
// then the reads in notes of the notes referenced outside those
// paragraphs (appendNoteReads; none when notes is nil). An element
// without both offsets is read as unknown.
func unaddressedRead(html string, n *htmlx.Node, notes map[string][]byte) []byte {
	if n.Start < 0 || n.End < 0 {
		return []byte("unknown\x00")
	}
	buf := []byte("story\x00")
	from := n.Start
	if n.Tag == "header" || n.Tag == "footer" {
		from = n.Off
	}
	stack := []*htmlx.Node{n}
	for len(stack) > 0 {
		e := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		if e != n && isParagraphTag(e.Tag) {
			if id, ok := e.Attr("id"); ok && e.Start >= from && e.End >= e.Start {
				buf = append(buf, html[from:e.Start]...)
				buf = append(buf, "\x00p "+id+"\x00"...)
				from = e.End
				continue
			}
		}
		for i := len(e.Kids) - 1; i >= 0; i-- {
			if e.Kids[i].Tag != "" {
				stack = append(stack, e.Kids[i])
			}
		}
	}
	buf = append(buf, html[from:n.End]...)
	if notes != nil {
		buf = appendNoteReads(buf, n, notes, true)
	}
	return buf
}

// appendNoteReads appends to buf, for each note reference (a sup with
// data-note and data-note-id) inside element n, in markup order, the
// note's read in notes ("" for a note read shows no body of). With
// skipAddressed, references inside a paragraph of n that has an id are
// left out: they are that paragraph's.
func appendNoteReads(buf []byte, n *htmlx.Node, notes map[string][]byte, skipAddressed bool) []byte {
	stack := []*htmlx.Node{n}
	for len(stack) > 0 {
		e := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		if skipAddressed && e != n && isParagraphTag(e.Tag) {
			if _, ok := e.Attr("id"); ok {
				continue
			}
		}
		if e.Tag == "sup" {
			kind, ok1 := e.Attr("data-note")
			id, ok2 := e.Attr("data-note-id")
			if ok1 && ok2 {
				key := noteKey(kind, id)
				buf = append(buf, "\x00note "+key+"\x00"...)
				buf = append(buf, notes[key]...)
			}
		}
		for i := len(e.Kids) - 1; i >= 0; i-- {
			if e.Kids[i].Tag != "" {
				stack = append(stack, e.Kids[i])
			}
		}
	}
	return buf
}

// isParagraphTag reports whether tag is one the renderer writes a
// paragraph as: p, or h1 to h6.
func isParagraphTag(tag string) bool {
	return tag == "p" || len(tag) == 2 && tag[0] == 'h' && tag[1] >= '1' && tag[1] <= '6'
}

// firstElement returns n's first child element, or nil.
func firstElement(n *htmlx.Node) *htmlx.Node {
	for _, k := range n.Kids {
		if k.Tag != "" {
			return k
		}
	}
	return nil
}

// writeParagraphBytes writes paragraph p's bytes to h with the stored
// paraId of every paragraph in them (p's own, and those of a text box
// inside it) left out: storing an id a paragraph was already addressed
// by (the repair every save writes, docs/contract.md section 6) does not
// change it. The address keys the comparison, so a paragraph whose id
// changed is still another paragraph.
func writeParagraphBytes(h hash.Hash, p *tree.Node) {
	writeXMLText(h, string(p.Bytes()), nil, nil)
}

// writeXMLText writes the XML text src to h as writeParagraphBytes
// writes a paragraph (every stored paraId of a paragraph left out),
// through the scratch buffer buf, which it returns for reuse, and calls
// element, when set, with the local name of each element tag.
func writeXMLText(h hash.Hash, src string, buf []byte, element func(local string)) []byte {
	from := 0
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			break // the tree wrote it, so it lexes; the rest is written as is
		}
		if t.IsElement() {
			local := t.Local(src)
			if element != nil {
				element(local)
			}
			if local == "p" {
				for a := range xmlscan.Attrs(src, t) {
					name := a.Name(src)
					if _, local, ok := strings.Cut(name, ":"); ok && local == "paraId" && !strings.HasPrefix(name, "xmlns:") {
						buf = append(buf[:0], src[from:a.Start]...)
						h.Write(buf)
						from = a.End()
					}
				}
			}
		}
		i = t.End
	}
	buf = append(buf[:0], src[from:]...)
	h.Write(buf)
	return buf
}

// paragraphChanges compares the paragraphs by address (rulings R1, R3):
// new ones and those whose read differs, and those that went.
func paragraphChanges(before, after paragraphs) (changed, deleted []string) {
	for _, id := range after.order {
		if b, ok := before.sums[id]; !ok || b != after.sums[id] {
			changed = append(changed, id)
		}
	}
	for _, id := range before.order {
		if _, ok := after.sums[id]; !ok {
			deleted = append(deleted, id)
		}
	}
	return changed, deleted
}

// Compare compares two documents' paragraphs by address, as an edit
// result's changed and deleted lists do (paragraphsByID with read's
// default render): changed are the paragraphs of after that are new or
// whose read differs, deleted those of before that after lacks.
func Compare(before, after *model.Document) (changed, deleted []string, err error) {
	b, _, err := paragraphsByID(before, view.Options{})
	if err != nil {
		return nil, nil, err
	}
	a, _, err := paragraphsByID(after, view.Options{})
	if err != nil {
		return nil, nil, err
	}
	changed, deleted = paragraphChanges(b, a)
	return changed, deleted, nil
}

// ParagraphCount is the number of paragraphs Compare and an edit result
// compare in d: its addressed paragraphs and those of its headers,
// footers and notes, each address once, without rendering.
func ParagraphCount(d *model.Document) int {
	ids := d.ParaIDs().IDs
	seen := map[string]bool{}
	for _, p := range d.XML.ShownParagraphs() {
		if id, ok := ids[p]; ok {
			seen[id.ID] = true
		}
	}
	for _, p := range view.StoryParagraphs(d) {
		if !p.Comment {
			seen[p.ID] = true
		}
	}
	return len(seen)
}
