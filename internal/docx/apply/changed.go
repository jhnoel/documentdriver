package apply

import (
	"crypto/sha256"
	"hash"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// paragraphs are a document's addressed paragraphs by address, in
// order, each as the hash of what read shows of it (paragraphRead): what
// a comparison needs, not a copy of the document's text.
type paragraphs struct {
	sums  map[string][sha256.Size]byte
	order []string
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
	r, err := view.RenderAgent(d, view.Markup, opt)
	if err != nil {
		return paragraphs{}, nil, err
	}
	shown := shownElements(r.HTML)
	ids := d.ParaIDs().IDs
	out := paragraphs{sums: map[string][sha256.Size]byte{}}
	add := func(id string, p *tree.Node) {
		if _, seen := out.sums[id]; seen {
			return
		}
		out.sums[id] = paragraphRead(shown, id, p)
		out.order = append(out.order, id)
	}
	for _, p := range d.XML.AllParagraphs() {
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
// element there with the start tags of the list item it leads and of
// that item's list (its label and list); for one it does not (in a text
// box), its bytes, since nothing else can tell a change of it. The two
// forms never hash alike.
func paragraphRead(shown map[string]string, id string, p *tree.Node) [sha256.Size]byte {
	h := sha256.New()
	if el, ok := shown[id]; ok {
		h.Write([]byte("shown\x00"))
		h.Write([]byte(el))
	} else {
		h.Write([]byte("hidden\x00"))
		writeParagraphBytes(h, p)
	}
	var sum [sha256.Size]byte
	h.Sum(sum[:0])
	return sum
}

// shownElements returns, for each paragraph of the agent markup html, by
// address, its element after the start tags of the list item it is the
// first child of and of that item's list (a list item's label and list
// are what read shows of its paragraph outside its own element). A
// repeated address keeps its first element (a header rendered for each
// section that uses it).
//
// The renderer escapes '<' and '>' in text and attribute values, so
// they delimit tags; it opens a paragraph as <p id="…" or <hN id="…"
// (the address first), and a paragraph holds no paragraph (a text box is
// a placeholder), so a paragraph's element ends at the first end tag of
// its name.
func shownElements(html string) map[string]string {
	out := map[string]string{}
	var lists []string // the start tags of the open lists, innermost last
	for i := strings.IndexByte(html, '<'); i >= 0 && i < len(html); {
		end := strings.IndexByte(html[i:], '>')
		if end < 0 {
			break
		}
		end += i + 1
		tag := html[i:end]
		next := end
		switch {
		case strings.HasPrefix(tag, "<ol ") || strings.HasPrefix(tag, "<ul ") || tag == "<ol>" || tag == "<ul>":
			lists = append(lists, tag)
		case tag == "</ol>" || tag == "</ul>":
			if len(lists) > 0 {
				lists = lists[:len(lists)-1]
			}
		default:
			name, id, ok := paragraphStart(tag)
			if !ok {
				break
			}
			stop := strings.Index(html[end:], "</"+name+">")
			if stop < 0 {
				break
			}
			next = end + stop + len("</"+name+">")
			if _, seen := out[id]; seen {
				break
			}
			var b strings.Builder
			if li := strings.LastIndexByte(html[:i], '<'); li >= 0 && strings.HasPrefix(html[li:i], "<li") && len(lists) > 0 {
				b.WriteString(lists[len(lists)-1])
				b.WriteString(html[li:i])
			}
			b.WriteString(html[i:next])
			out[id] = b.String()
		}
		k := strings.IndexByte(html[next:], '<')
		if k < 0 {
			break
		}
		i = next + k
	}
	return out
}

// paragraphStart reports whether tag is a paragraph's start tag as the
// renderer writes it (<p id="…"…> or <h1 id="…"…> to <h6 …>), with its
// name and address.
func paragraphStart(tag string) (name, id string, ok bool) {
	switch {
	case strings.HasPrefix(tag, "<p "):
		name = "p"
	case len(tag) > 3 && tag[1] == 'h' && tag[2] >= '1' && tag[2] <= '6' && tag[3] == ' ':
		name = tag[1:3]
	default:
		return "", "", false
	}
	rest, ok := strings.CutPrefix(tag[1+len(name):], ` id="`)
	if !ok {
		return "", "", false
	}
	id, _, ok = strings.Cut(rest, `"`)
	return name, xmlscan.DecodeAttr(id), ok
}

// writeParagraphBytes writes paragraph p's bytes to h with the stored
// paraId of every paragraph in them (p's own, and those of a text box
// inside it) left out: storing an id a paragraph was already addressed
// by (the repair every save writes, docs/contract.md section 6) does not
// change it. The address keys the comparison, so a paragraph whose id
// changed is still another paragraph.
func writeParagraphBytes(h hash.Hash, p *tree.Node) {
	src := string(p.Bytes())
	from := 0
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			break // the tree wrote it, so it lexes; the rest is written as is
		}
		if t.IsElement() && t.Local(src) == "p" {
			for a := range xmlscan.Attrs(src, t) {
				name := a.Name(src)
				if _, local, ok := strings.Cut(name, ":"); ok && local == "paraId" && !strings.HasPrefix(name, "xmlns:") {
					h.Write([]byte(src[from:a.Start]))
					from = a.End()
				}
			}
		}
		i = t.End
	}
	h.Write([]byte(src[from:]))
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
	for _, p := range d.XML.AllParagraphs() {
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
