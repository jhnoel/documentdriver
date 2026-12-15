package ops

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// placeFunc places new content seg in container before node before (nil:
// at its end), as replaceContent's place does.
type placeFunc func(container, before *tree.Node, seg []html.Atom) error

// placeBesideLinks places seg, new content going into paragraph p just
// before tail (nil: at p's end), so that text the html links where a
// hyperlink beside that place links goes into that hyperlink rather than
// into a second one beside it (hrefs maps the part's relationship ids
// to their targets):
//
//   - a hyperlink right after (kept content, direct mode) takes the atoms
//     linking to its target at seg's end, at its start;
//   - a hyperlink right before that holds live content (kept content, or
//     a kept piece), with nothing but deletions and markers between,
//     takes those at seg's start, at its end;
//   - otherwise, where the content right before tail is all deleted
//     (track mode: the old content stays as the author's deletion), each
//     hyperlink there holding nothing live takes, in document order, the
//     first run of atoms linking to its target that follows what the
//     hyperlinks before it took, at its end, and the atoms before that
//     run go just before it: with nothing live between, every atom
//     reads in its place, and rejecting gives the old links back.
//
// The rest goes before tail.
func placeBesideLinks(place placeFunc, p, tail *tree.Node, seg []html.Atom, hrefs map[string]string) error {
	if len(seg) == 0 {
		return nil
	}
	if tail != nil && model.IsW(tail, "hyperlink") {
		var in []html.Atom
		seg, in = splitLinked(seg, view.HyperlinkHref(tail, hrefs), true)
		if err := place(tail, tail.FirstElement(), in); err != nil {
			return err
		}
	}
	prev := p.LastChild()
	if tail != nil {
		prev = tail.PrevSibling()
	}
	for prev != nil && !model.IsElement(prev) {
		prev = prev.PrevSibling()
	}
	if hl := liveLinkBefore(prev); hl != nil {
		in, out := splitLinked(seg, view.HyperlinkHref(hl, hrefs), false)
		if err := place(hl, nil, in); err != nil {
			return err
		}
		return place(p, tail, out)
	}
	from := 0
	for _, hl := range deadLinks(prev) {
		href := view.HyperlinkHref(hl, hrefs)
		start := from
		for start < len(seg) && !linksTo(seg[start], href) {
			start++
		}
		end := start
		for end < len(seg) && linksTo(seg[end], href) {
			end++
		}
		if start == end {
			continue
		}
		if err := place(p, hl, seg[from:start]); err != nil {
			return err
		}
		if err := place(hl, nil, unlinked(seg[start:end], href)); err != nil {
			return err
		}
		from = end
	}
	return place(p, tail, seg[from:])
}

// deadLinks returns, in document order, the hyperlinks holding nothing
// live among last and the elements before it that hold no live content
// (deletions, markers, such hyperlinks), up to the first that does.
func deadLinks(last *tree.Node) []*tree.Node {
	var out []*tree.Node
	for n := last; n != nil; n = model.PrevElement(n) {
		switch {
		case model.IsRevDel(n), model.Classify(n) == model.KindMarker:
		case model.IsW(n, "hyperlink") && !holdsLive(n):
			out = append(out, n)
		default:
			slices.Reverse(out)
			return out
		}
	}
	slices.Reverse(out)
	return out
}

// linksTo reports whether new atom a is text the html links to href
// (outside a field), as splitLinked takes it into a hyperlink.
func linksTo(a html.Atom, href string) bool {
	return a.Link.OK && a.Link.V == href && !a.Field.OK
}

// holdsLive reports whether hyperlink hl holds content that is not
// deleted: any child element but a deletion or a marker.
func holdsLive(hl *tree.Node) bool {
	for c := hl.FirstElement(); c != nil; c = model.NextElement(c) {
		if !model.IsRevDel(c) && model.Classify(c) != model.KindMarker {
			return true
		}
	}
	return false
}

// liveLinkBefore returns the hyperlink holding live content (holdsLive)
// that is last, or that comes right before last past deletions and
// markers only (the old content after the link, deleted: new content
// that follows the link's kept content still continues it), or that
// ends a smart tag or custom XML there; nil for none.
func liveLinkBefore(last *tree.Node) *tree.Node {
	for n := last; n != nil; n = model.PrevElement(n) {
		switch {
		case model.IsW(n, "hyperlink"):
			if holdsLive(n) {
				return n
			}
			return nil
		case model.IsW(n, "smartTag"), model.IsW(n, "customXml"):
			// A link at the end of a smart tag or custom XML (the tree's
			// depth is the tokenizer's, capped).
			last := n.LastChild()
			for last != nil && !model.IsElement(last) {
				last = last.PrevSibling()
			}
			return liveLinkBefore(last)
		case model.IsRevDel(n), model.Classify(n) == model.KindMarker:
		default:
			return nil
		}
	}
	return nil
}
