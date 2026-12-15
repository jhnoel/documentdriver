package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// reusingLinks returns the hyperlink allocator of a paragraph being
// replaced, called before its content goes, with p's hyperlink ids
// looked up in the relationships of part: a link to a target one of
// p's own hyperlinks names takes that hyperlink's relationship, in
// document order (Word gives each link its own relationship, so read's
// markup sent back keeps every r:id and writes nothing), with the
// relationships prefix declared on part when declare is set (never for
// a private copy); once those are used up it is next's (the allocator
// of the paragraph's part). owns reports whether a target is one of p's
// own links not yet used (build.Options.OwnLink).
func (env *Env) reusingLinks(part string, p *tree.Node, next func(string) (string, error), declare bool) (alloc func(string) (string, error), owns func(string) bool, err error) {
	rels, err := env.WS.Package().Rels(part)
	if err != nil {
		return nil, nil, err
	}
	byID := map[string]string{}
	for _, rel := range rels.All() {
		if ctypes.Is(rel.Type, ctypes.RelHyperlink) && rel.External() {
			byID[rel.ID] = rel.Target
		}
	}
	queue := map[string][]string{}
	p.Walk(func(n *tree.Node) bool {
		if model.IsW(n, "hyperlink") {
			if id, ok := model.Attr(n, "id"); ok {
				if t, ok := byID[id]; ok {
					queue[t] = append(queue[t], id)
				}
			}
		}
		return true
	})
	return func(target string) (string, error) {
		if ids := queue[target]; len(ids) > 0 {
			queue[target] = ids[1:]
			if !declare {
				return ids[0], nil
			}
			return ids[0], env.declareRelPrefix(part)
		}
		return next(target)
	}, func(target string) bool { return len(queue[target]) > 0 }, nil
}
