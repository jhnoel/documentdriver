package edit

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// newText is the new formula or SubAddress of a cell renameRefs rewrites.
type newText struct {
	at, attr, text string
	ord            int
}

// renameRefs rewrites what names page i of the drawing's pages by its
// name (its Name or its NameU) to name it name: formulas and hyperlinks
// into the drawing (scanPageNames). Call it before the page is renamed. It
// returns the addresses of the page shapes and pages it rewrote, once
// each.
func (w *Workspace) renameRefs(i int, name string) ([]string, error) {
	names := w.pageNamesNow()
	to := func(old string, link bool) (string, bool) {
		at, n, ok := names.match(old, link)
		if !ok || at != i {
			return "", false
		}
		return name + old[n:], true
	}
	var parts []string
	found := map[string][]newText{}
	w.scanPageNames(func(c cellRef) {
		attr, change := "F", formula.MapPages
		if c.link {
			attr = "V"
			change = func(s string, to func(string, bool) (string, bool)) (string, bool) { return to(s, true) }
		}
		text, ok := change(c.text, to)
		if !ok || text == c.text {
			return
		}
		if found[c.part] == nil {
			parts = append(parts, c.part)
		}
		found[c.part] = append(found[c.part], newText{at: c.at, attr: attr, text: text, ord: c.ord})
	})
	var changed []string
	seen := map[string]bool{}
	for _, part := range parts {
		if err := w.setTexts(part, found[part]); err != nil {
			return nil, err
		}
		for _, t := range found[part] {
			if !seen[t.at] && strings.HasPrefix(t.at, "page") {
				seen[t.at] = true
				changed = append(changed, t.at)
			}
		}
	}
	return changed, nil
}

// setTexts writes the new texts, in the order of their cells, to part.
func (w *Workspace) setTexts(part string, texts []newText) error {
	d, err := w.core.Tree(part)
	if err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	byOrd := make(map[int]newText, len(texts))
	for _, t := range texts {
		byOrd[t.ord] = t
	}
	ord := 0
	d.Root().Walk(func(n *tree.Node) bool {
		if err != nil || !isElem(n, vsd.ElemCell) {
			return err == nil
		}
		ord++
		t, ok := byOrd[ord]
		if !ok {
			return true
		}
		el := n.Parent()
		for isElem(el, vsd.ElemRow) || isElem(el, vsd.ElemSection) {
			el = el.Parent()
		}
		err = w.cellTarget(part, t.at, el).SetNodeAttr(n, t.attr, t.text)
		return true
	})
	if err != nil {
		return fmt.Errorf("vsdx edit: %s: %w", part, err)
	}
	return nil
}
