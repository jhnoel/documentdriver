package apply

import (
	"bytes"
	"crypto/sha256"
	"fmt"
	"slices"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// The stored copies of text boxes (model.BoxCopy). Operations edit the
// copy read shows. When they are done, boxCopies.sync writes what changed
// there into the other copies that read the same before the plan, so both
// keep one text; a copy that read differently is left as it was, and
// the result says so (a text-box-copy hazard).

// hazardBoxCopy is the kind of the hazard of a changed text box whose
// stored copy reads differently.
const hazardBoxCopy = "text-box-copy"

// boxCopies are the stored copies of a package's text boxes before a
// plan.
type boxCopies struct {
	list []*boxCopy
	// skipped are the parts that hold none.
	skipped map[string]bool
	// byBytes finds a copy an operation wrote again as new nodes, by the
	// bytes it had.
	byBytes map[[sha256.Size]byte]*boxCopy
}

// boxCopy is one model.BoxCopy before a plan.
type boxCopy struct {
	pair model.BoxCopy
	// same: the copy read as the shown boxes do.
	same bool
	// shown are the shown boxes, and other the hash of the copy's.
	shown []boxState
	other [sha256.Size]byte
}

// boxState is a text box before a plan: its paragraphs with the hash of
// each, and the hash of what lies around them.
type boxState struct {
	paras []*tree.Node
	sums  [][sha256.Size]byte
	frame [sha256.Size]byte
}

// boxStories returns the parts that hold ws's stories; the main document
// alone when its relationships cannot be read, which an operation that
// needs them reports.
func boxStories(ws *docxedit.Workspace) []string {
	parts, err := ws.StoryParts()
	if err != nil {
		return []string{ws.DocumentPart()}
	}
	return parts
}

// mayHoldCopy reports whether part name of ws may hold a stored copy of
// a text box, from its bytes: only such a part is parsed.
func mayHoldCopy(ws *docxedit.Workspace, name string) bool {
	part, err := ws.Package().Part(name)
	if err != nil {
		return false
	}
	b, err := part.Bytes()
	return err == nil && bytes.Contains(b, []byte("txbxContent")) && bytes.Contains(b, []byte("AlternateContent"))
}

// findBoxCopies records the stored copies of the text boxes in ws's
// stories, nil when there are none. A part that does not parse has none.
func findBoxCopies(ws *docxedit.Workspace) *boxCopies {
	parts := boxStories(ws)
	out := &boxCopies{skipped: map[string]bool{}, byBytes: map[[sha256.Size]byte]*boxCopy{}}
	for _, name := range parts {
		if !mayHoldCopy(ws, name) {
			out.skipped[name] = true
			continue
		}
		doc, err := ws.Tree(name)
		if err != nil || doc.Root() == nil {
			continue
		}
		for _, pair := range model.FindTextBoxes(doc.Root()).Copies {
			c := &boxCopy{pair: pair, same: pair.Same(), other: nodesSum(pair.Other)}
			for _, s := range pair.Shown {
				c.shown = append(c.shown, stateOf(s))
			}
			out.list = append(out.list, c)
			if _, ok := out.byBytes[c.other]; !ok {
				out.byBytes[c.other] = c
			}
		}
	}
	if len(out.list) == 0 {
		return nil // sync has nothing to do
	}
	return out
}

// stateOf returns the boxState of the text box content.
func stateOf(content *tree.Node) boxState {
	var s boxState
	in := map[*tree.Node]bool{}
	for _, p := range model.ParagraphsIn(content) {
		s.paras = append(s.paras, p.Node)
		s.sums = append(s.sums, nodesSum([]*tree.Node{p.Node}))
		in[p.Node] = true
	}
	h := sha256.New()
	content.Walk(func(n *tree.Node) bool {
		if in[n] {
			return false
		}
		if n.Kind() == tree.ElementNode {
			h.Write(n.StartTag())
			return true
		}
		h.Write([]byte(n.RawString()))
		return true
	})
	h.Sum(s.frame[:0])
	return s
}

// nodesSum is the hash of the bytes of nodes, the stored paraIds left out
// (writeParagraphBytes).
func nodesSum(nodes []*tree.Node) [sha256.Size]byte {
	h := sha256.New()
	for _, n := range nodes {
		writeParagraphBytes(h, n)
	}
	var sum [sha256.Size]byte
	h.Sum(sum[:0])
	return sum
}

// sync writes what the plan changed in the shown text boxes of ws into
// the stored copies that read the same before it, a paragraph at a time
// where the box kept its paragraphs. It returns a hazard for each changed
// box whose copy read differently and stays as it was.
func (b *boxCopies) sync(ws *docxedit.Workspace) ([]Hazard, error) {
	if b == nil {
		return nil, nil
	}
	parts := boxStories(ws)
	known := make(map[*tree.Node]*boxCopy, len(b.list))
	for _, c := range b.list {
		known[c.pair.Other[0]] = c
	}
	var hazards []Hazard
	for _, name := range parts {
		if b.skipped[name] {
			continue
		}
		doc, err := ws.Tree(name)
		if err != nil || doc.Root() == nil {
			continue
		}
		// Inner boxes first: a box's own change is then in its bytes.
		var found []Hazard
		for _, pair := range slices.Backward(model.FindTextBoxes(doc.Root()).Copies) {
			c, ok := known[pair.Other[0]]
			if !ok {
				c, ok = b.byBytes[nodesSum(pair.Other)]
			}
			if !ok || !c.changed(pair) {
				continue
			}
			switch left := nodesSum(pair.Other) == c.other; {
			case !c.same && left:
				found = append(found, Hazard{Kind: hazardBoxCopy, ID: hostAddress(ws, name, pair.Host),
					Detail: "the text box is stored twice and the copy for older programs read differently before the plan; the plan changed the text read shows and left that copy as it was"})
			case c.same && (left || !pair.Same()):
				if err := c.write(ws.Core(), name, pair); err != nil {
					return nil, fmt.Errorf("copy a text box: %w", err)
				}
			}
		}
		slices.Reverse(found)
		hazards = append(hazards, found...)
	}
	return hazards, nil
}

// changed reports whether pair's shown boxes differ from c's.
func (c *boxCopy) changed(pair model.BoxCopy) bool {
	if len(pair.Shown) != len(c.shown) {
		return true
	}
	for i, s := range pair.Shown {
		now := stateOf(s)
		if now.frame != c.shown[i].frame || !slices.Equal(now.sums, c.shown[i].sums) {
			return true
		}
	}
	return false
}

// write makes pair's stored copy hold what its shown boxes hold.
func (c *boxCopy) write(w *core.Workspace, part string, pair model.BoxCopy) error {
	if len(pair.Shown) != len(pair.Other) {
		return nil // a box went or came: the drawing itself was edited
	}
	h := w.Story(part, "text box copy", pair.Host)
	for i, s := range pair.Shown {
		was, now := c.shown[min(i, len(c.shown)-1)], stateOf(s)
		copies := model.ParagraphsIn(pair.Other[i])
		if len(pair.Shown) != len(c.shown) || now.frame != was.frame || len(now.sums) != len(was.sums) || len(copies) != len(now.paras) {
			if err := copyContent(h, pair.Other[i], s); err != nil {
				return err
			}
			continue
		}
		for j, p := range now.paras {
			if now.sums[j] == was.sums[j] {
				continue
			}
			if err := copyContent(h, copies[j].Node, p); err != nil {
				return err
			}
		}
	}
	return nil
}

// copyContent replaces the content of element to of h's region by copies
// of from's.
func copyContent(h *core.Handle, to, from *tree.Node) error {
	for _, n := range to.Elements() {
		if err := h.RemoveNode(n); err != nil {
			return err
		}
	}
	for n := range from.ElementsSeq() {
		c, err := h.Workspace().Copy(n)
		if err != nil {
			return err
		}
		// from holds these elements in this order already.
		if err := h.PlaceUnlisted(to, c, docxedit.W("txbxContent")); err != nil {
			return err
		}
	}
	return nil
}

// hostAddress is the address of paragraph p of part, or the part's name
// when it has none.
func hostAddress(ws *docxedit.Workspace, part string, p *tree.Node) string {
	if part == ws.DocumentPart() {
		if id, ok := ws.ParaID(p); ok {
			return id.ID
		}
	}
	if v, ok := model.Attr(p, "paraId"); ok && model.IsStoredParaID(v) {
		return v
	}
	return part
}
