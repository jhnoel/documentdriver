package edit

import (
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Join is one paragraph join a plan made: Absorbed's identity is gone and
// Survivor's remains (addresses as read shows them at open, or ids bound
// since).
type Join struct {
	Survivor, Absorbed string
}

// HasContent reports whether paragraph p has live content: an element
// other than its properties, a pending deletion, a body-level range
// marker, or an insertion, hyperlink, simple field or other inline
// wrapper that holds no live content itself. A simple field with nothing
// in it counts: Word computes its result. A hyperlink left with only deleted content or range
// markers goes when its deletion is accepted (revision.accept's
// DropEmptiedLinks, and direct mode after it), so it is not the content
// an identity follows: direct mode, which joins before it drops the
// link, decides as track then accept does (ruling B37, R9).
func HasContent(p *tree.Node) bool {
	for _, c := range p.Children() {
		if !model.IsElement(c) || model.IsW(c, "pPr") || model.IsRevDel(c) ||
			slices.ContainsFunc(model.BodyMilestones, func(l string) bool { return model.IsW(c, l) }) {
			continue
		}
		if isWrapper(c) && !HasContent(c) && !(model.IsW(c, "fldSimple") && c.FirstElement() == nil) {
			continue
		}
		if model.IsW(c, "smartTagPr") || model.IsW(c, "customXmlPr") || model.IsW(c, "fldData") {
			continue // properties of the wrapper p is
		}
		return true
	}
	return false
}

// inlineWrappers are the elements around paragraph content that show
// nothing of their own, besides the insertion wrappers.
var inlineWrappers = []string{"hyperlink", "fldSimple", "smartTag", "customXml", "dir", "bdo"}

// isWrapper reports whether n is an insertion or one of the
// inlineWrappers: it has live content when something in it has.
func isWrapper(n *tree.Node) bool {
	return model.IsRevIns(n) || slices.ContainsFunc(inlineWrappers, func(l string) bool { return model.IsW(n, l) })
}

// IdentityMoves reports whether joining paragraph absorbed into survivor
// (absorbed's mark removed, its content moved to the front of survivor)
// moves absorbed's identity onto survivor: when absorbed has live content
// and survivor has none, the joined paragraph is absorbed's text and
// keeps its id. It is evaluated before the content moves. This is the
// one rule: the settled final and original views and every operation
// that joins paragraphs decide by it.
func IdentityMoves(absorbed, survivor *tree.Node) bool {
	return HasContent(absorbed) && !HasContent(survivor)
}

// JoinParagraphs records that paragraph absorbed is being joined into
// survivor through region h, in any story part (the body, a header, a
// footer, a note or a text box in one): call it before moving the
// content. When the identity moves (IdentityMoves), survivor takes
// absorbed's w14:paraId and w14:textId, both its stored attributes and,
// in the main document part, its binding (an unstored id there is
// written at Finish); otherwise survivor keeps its own. A paragraph
// outside the main document part is named by its address as read shows
// it (storyAddress: its stored w14:paraId, with "~n" for the n-th
// sharing it across the other stories, and none where a body paragraph
// holds that address). Either way the address that is gone stays
// recorded: the registry refuses it from then on, naming the survivor
// (Registry.Joined), and Joins lists the join for the plan's result. A
// paragraph that has no address is not recorded, so the address another
// part's paragraph holds keeps resolving to it (ruling B45). It returns
// the surviving id (ruling B37: the rule is the same in every story).
func (w *Workspace) JoinParagraphs(h *core.Handle, survivor, absorbed *tree.Node) (string, error) {
	main := h.Part() == w.doc
	sid, aid := w.ids[survivor], w.ids[absorbed]
	if !main {
		var err error
		if sid.ID, err = w.storyAddress(survivor); err != nil {
			return "", err
		}
		if aid.ID, err = w.storyAddress(absorbed); err != nil {
			return "", err
		}
	}
	keep, gone := sid.ID, aid.ID
	if IdentityMoves(absorbed, survivor) {
		keep, gone = aid.ID, sid.ID
		for _, local := range []string{"paraId", "textId"} {
			from, to := storedAttr(absorbed, local), storedAttr(survivor, local)
			switch {
			case from != "":
				v, _ := absorbed.Attr(from)
				if to == "" {
					to = W14.Prefix + ":" + local
					if err := w.core.EnsureRootNamespace(h.Part(), W14.Prefix, W14.URIs[0], true); err != nil {
						return "", err
					}
				}
				if err := h.SetNodeAttr(survivor, to, v); err != nil {
					return "", err
				}
			case to != "":
				if err := h.RemoveNodeAttr(survivor, to); err != nil {
					return "", err
				}
			}
		}
		if _, ok := w.ids[absorbed]; ok && main {
			w.ids[survivor] = aid
			w.repaired[survivor] = w.repaired[absorbed]
		} else if !main && w.reg.story != nil {
			w.reg.story[survivor] = aid.ID
		}
	}
	if gone != "" && keep != "" {
		w.joins = append(w.joins, Join{Survivor: keep, Absorbed: gone})
		if main {
			w.reg.join(gone, keep, survivor)
		} else if gone != keep {
			// Outside the main document the registry binds no
			// paragraph: the survivor is found by its stored id. The
			// gone address is read's, so it never names a paragraph of
			// another part that stays.
			w.reg.joined[gone] = keep
		}
	}
	return keep, nil
}

// storyAddress returns the address read shows for paragraph p of a story
// part other than the main document's (view.StoryParagraphs): its stored
// w14:paraId in upper case, "~n" for the n-th paragraph of the other
// stories sharing it, or "" when it has no stored id or a main-document
// paragraph holds that address (the body paragraph wins it, and keeps
// it once an earlier join took it away, as an address already recorded
// gone does). The numbering is that of the stories as they stood at the
// plan's first join outside the main document part, a survivor taking
// the address of the paragraph whose identity moved onto it; a paragraph
// made since, whose id is fresh, is its stored id.
func (w *Workspace) storyAddress(p *tree.Node) (string, error) {
	addr := storedParaID(p)
	if addr == "" {
		return "", nil
	}
	if w.reg.story == nil {
		idx, err := w.storyAddresses()
		if err != nil {
			return "", err
		}
		w.reg.story = idx
	}
	if a, ok := w.reg.story[p]; ok {
		addr = a
	}
	_, body := w.reg.paras[addr]
	_, lost := w.reg.joined[addr]
	if addr == "" || body || lost {
		return "", nil
	}
	return addr, nil
}

// storyAddresses numbers the paragraphs of the other stories (headers,
// footers, notes, comments: StoryParts after the main document part)
// that have a stored w14:paraId as read does: the id in upper case, and
// "~n" for the n-th sharing it, counted across the parts in order, each
// in document order. It walks each part once.
func (w *Workspace) storyAddresses() (map[*tree.Node]string, error) {
	parts, err := w.StoryParts()
	if err != nil {
		return nil, err
	}
	out := map[*tree.Node]string{}
	seen := map[string]int{}
	for _, name := range parts {
		if name == w.doc {
			continue
		}
		doc, err := w.Tree(name)
		if err != nil || doc.Root() == nil {
			continue // read leaves an unreadable story out, and so does the resolver
		}
		doc.Root().Walk(func(n *tree.Node) bool {
			if !model.IsW(n, "p") {
				return true
			}
			if v, ok := model.Attr(n, "paraId"); ok {
				base := strings.ToUpper(v)
				seen[base]++
				out[n] = base
				if k := seen[base]; k > 1 {
					out[n] = base + "~" + strconv.Itoa(k)
				}
			}
			return true
		})
	}
	return out, nil
}

// storedParaID returns paragraph p's stored w14:paraId in upper case, or
// "".
func storedParaID(p *tree.Node) string {
	name := storedAttr(p, "paraId")
	if name == "" {
		return ""
	}
	v, _ := p.Attr(name)
	return strings.ToUpper(v)
}

// storedAttr returns the qualified name of p's attribute with local name
// local (any prefix), or "".
func storedAttr(p *tree.Node, local string) string {
	for _, a := range p.Attrs() {
		if strings.HasPrefix(a.Name, "xmlns:") {
			continue
		}
		if a.Name == local || strings.HasSuffix(a.Name, ":"+local) {
			return a.Name
		}
	}
	return ""
}

// Joins returns the paragraph joins made so far, in order.
func (w *Workspace) Joins() []Join { return slices.Clone(w.joins) }
