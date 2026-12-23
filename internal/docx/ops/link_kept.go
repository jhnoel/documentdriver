package ops

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// keptLinks maps the address of each piece atoms send back to the link
// the html gives it (unset for none).
func keptLinks(atoms []html.Atom) map[string]html.Opt[string] {
	out := map[string]html.Opt[string]{}
	for _, a := range atoms {
		if isKept(a) {
			out[a.Ref] = a.Link
		}
	}
	return out
}

// relinkKept puts kept piece k of paragraph p (through h) in the link
// the html gives it (want, unset for none) when the hyperlink it lies in
// says otherwise: out of that hyperlink (unlinkKept), then, for a link,
// into the hyperlink to want right before it or right after it
// (linkKept), or into a new one. The piece's own nodes stay as they are;
// only the hyperlink around them changes. before and after are the new
// content the html has on either side of the piece; hrefs maps the
// part's relationship ids to their targets, and opt writes a new
// hyperlink as build.Inline does. A piece whose nodes do not sit
// directly in the hyperlink or the paragraph cannot be moved and is
// refused.
func relinkKept(h *core.Handle, rev *revise.Reviser, p *tree.Node, k kept, want html.Opt[string], before, after []html.Atom, hrefs map[string]string, opt build.Options) error {
	hl := enclosingLink(p, k.nodes[0])
	if !linkDiffers(hl, want, hrefs) {
		return nil
	}
	parent := k.nodes[0].Parent()
	for _, n := range k.nodes[1:] {
		if n.Parent() != parent {
			return reject("operation_failed", "html", "%s sits inside a hyperlink or another wrapper and cannot be moved out of its place", k.ref)
		}
	}
	if hl != nil {
		if parent != hl || hl.Parent() != p {
			return reject("operation_failed", "html", "%s sits inside a hyperlink or another wrapper and cannot be moved out of its place", k.ref)
		}
		if err := unlinkKept(h, rev, hl, k.nodes); err != nil {
			return err
		}
	}
	if !want.OK {
		return nil
	}
	if k.nodes[0].Parent() != p {
		return reject("operation_failed", "html", "%s sits inside a wrapper and cannot be put in a link", k.ref)
	}
	return linkKept(h, p, k.nodes, want.V, before, after, hrefs, opt)
}

// movesLink reports whether the html puts any of the pieces sent (by
// address) of paragraph p in a link other than the one read shows it in
// (want: the link the html gives each; hrefs: the part's link targets),
// out of a link or into one.
func movesLink(p *tree.Node, sent []string, pieces map[string]kept, want map[string]html.Opt[string], hrefs map[string]string) bool {
	for _, ref := range sent {
		if linkDiffers(enclosingLink(p, pieces[ref].nodes[0]), want[ref], hrefs) {
			return true
		}
	}
	return false
}

// linkDiffers reports whether a piece in hyperlink hl (nil: in none)
// is not in the link want (unset: none) the html gives it; hrefs maps
// the part's relationship ids to their targets.
func linkDiffers(hl *tree.Node, want html.Opt[string], hrefs map[string]string) bool {
	if hl == nil {
		return want.OK
	}
	return !want.OK || view.HyperlinkHref(hl, hrefs) != want.V
}

// enclosingLink is the innermost hyperlink of paragraph p that holds n;
// nil for none.
func enclosingLink(p, n *tree.Node) *tree.Node {
	for c := n.Parent(); c != nil && c != p; c = c.Parent() {
		if model.IsW(c, "hyperlink") {
			return c
		}
	}
	return nil
}

// unlinkKept takes nodes, children of hyperlink hl in order, out of it:
// hl is split around them (each half keeps hl's attributes and the
// content on its side, deleted content included, so rejecting leaves
// the text in its place) and the hyperlink left holding only them is
// replaced by them. The half after them is recorded with rev, so it goes
// if settling the deletions leaves it empty, as hl does.
func unlinkKept(h *core.Handle, rev *revise.Reviser, hl *tree.Node, nodes []*tree.Node) error {
	kids := hl.Children()
	i, j := slices.Index(kids, nodes[0]), slices.Index(kids, nodes[len(nodes)-1])
	if i < 0 || j < i {
		return nil
	}
	if slices.ContainsFunc(kids[j+1:], model.IsElement) {
		right, err := h.SplitAt(hl, j+1, nil)
		if err != nil {
			return err
		}
		rev.NoteLink(h, right)
	}
	w := hl
	if slices.ContainsFunc(kids[:i], model.IsElement) {
		var err error
		if w, err = h.SplitAt(hl, i, nil); err != nil {
			return err
		}
	}
	return h.Unwrap(w)
}

// errInLink refuses new content the html does not have in a link, between
// two kept pieces one wrapper inside that link holds.
func errInLink() error {
	return reject("operation_failed", "html", "the html takes the text between two kept pieces out of the hyperlink they are in, and a wrapper inside the hyperlink holds both: keep the text in the link")
}

// linksOnly reports whether every atom of seg links to href.
func linksOnly(seg []html.Atom, href string) bool {
	return !slices.ContainsFunc(seg, func(a html.Atom) bool { return !linksTo(a, href) })
}

// cutLink splits hyperlink hl (through h) before its child at and puts
// seg, new content that is not in the link, between the halves. A
// hyperlink's extent has no revision form, so a tracked cut is refused.
// It returns the second half, which holds at and what follows it.
func cutLink(env *Env, h *core.Handle, place placeFunc, hl, at *tree.Node, seg []html.Atom, hrefs map[string]string) (*tree.Node, error) {
	if env.Mode == ModeTrack {
		return nil, reject("refused_in_mode", "html", "text cannot be put between two parts of a link as a tracked change unless it is in the link; use change_mode direct")
	}
	right, err := h.SplitAt(hl, slices.Index(hl.Children(), at), nil)
	if err != nil {
		return nil, err
	}
	return right, placeBesideLinks(place, hl.Parent(), right, seg, hrefs)
}

// linkKept puts nodes, children of paragraph p in order, into a
// hyperlink to href: at the end of the hyperlink to href right before
// them when the new content between (before) all links to href, or at
// the start of the one right after them when no new content comes
// between (after is empty), each past deletions and markers, which go
// into it too, so the order stays; otherwise into a new hyperlink put
// where they are.
func linkKept(h *core.Handle, p *tree.Node, nodes []*tree.Node, href string, before, after []html.Atom, hrefs map[string]string, opt build.Options) error {
	first, last := nodes[0], nodes[len(nodes)-1]
	if !slices.ContainsFunc(before, func(a html.Atom) bool { return !linksTo(a, href) }) {
		if hl := linkBeside(p, model.PrevElement(first), href, hrefs, model.PrevElement); hl != nil {
			return moveRange(h, hl, model.NextElement(hl), last, false)
		}
	}
	if len(after) == 0 {
		if hl := linkBeside(p, model.NextElement(last), href, hrefs, model.NextElement); hl != nil {
			return moveRange(h, hl, first, model.PrevElement(hl), true)
		}
	}
	hl, err := build.Hyperlink(h, p, first, href, opt)
	if err != nil {
		return buildRejection(err, "html")
	}
	return moveRange(h, hl, first, last, false)
}

// linkBeside returns the hyperlink to href, a child of p, that n is or
// that comes after deletions and markers stepping from n with step; nil
// for none.
func linkBeside(p, n *tree.Node, href string, hrefs map[string]string, step func(*tree.Node) *tree.Node) *tree.Node {
	for ; n != nil; n = step(n) {
		switch {
		case model.IsRevDel(n), model.Classify(n) == model.KindMarker:
		case model.IsW(n, "hyperlink") && n.Parent() == p && view.HyperlinkHref(n, hrefs) == href:
			return n
		default:
			return nil
		}
	}
	return nil
}

// moveRange moves the sibling elements from first to last inclusive
// into hl, in order: at its start (front) or at its end.
func moveRange(h *core.Handle, hl, first, last *tree.Node, front bool) error {
	var els []*tree.Node
	for n := first; n != nil; n = model.NextElement(n) {
		els = append(els, n)
		if n == last {
			break
		}
	}
	if front {
		for _, n := range slices.Backward(els) {
			if err := h.Prepend(hl, n); err != nil {
				return err
			}
		}
		return nil
	}
	for _, n := range els {
		if err := h.Append(hl, n); err != nil {
			return err
		}
	}
	return nil
}
