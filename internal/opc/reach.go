package opc

import (
	"maps"
	"slices"
)

// Reach walks the package's internal relationships breadth first from
// source (a part name, or "/" for the package's own relationships) and
// returns every part it reaches, by PartKey: source itself when it is a
// part, and only parts the package has. A part for which skip returns
// true (skip may be nil) is neither returned nor walked from. visit, when
// not nil, sees every internal relationship to a part the package has,
// with the part whose relationships hold it, once per relationship,
// skipped targets included. complete is false when some relationships
// part on the way could not be read: what it names is unknown, so a
// caller proving that nothing else reaches a part must not rely on the
// walk.
func (p *Package) Reach(source string, skip func(name string) bool, visit func(src string, r Relationship, target string)) (parts map[string]string, complete bool) {
	parts = map[string]string{}
	complete = true
	if source != "/" {
		if !p.Has(source) {
			return parts, true
		}
		parts[PartKey(source)] = source
	}
	for queue := []string{source}; len(queue) > 0; queue = queue[1:] {
		src := queue[0]
		rels, err := p.Rels(src)
		if err != nil {
			complete = false
			continue
		}
		for _, r := range rels.All() {
			if r.External() {
				continue
			}
			target, err := rels.TargetPart(r)
			if err != nil || !p.Has(target) {
				continue
			}
			if visit != nil {
				visit(src, r, target)
			}
			k := PartKey(target)
			if _, seen := parts[k]; seen || (skip != nil && skip(target)) {
				continue
			}
			parts[k] = target
			queue = append(queue, target)
		}
	}
	return parts, complete
}

// OnlyFrom returns the parts that starts reach through internal
// relationships, starts included, and that nothing else refers to: not
// the package's relationships, nor any part outside the result, reached
// from the package or not. The names are sorted. It returns none when a
// relationships part outside them cannot be read, since what that names
// is unknown.
func (p *Package) OnlyFrom(starts []string) []string {
	owned, kept := map[string]string{}, map[string]string{}
	for _, s := range starts {
		if _, seen := owned[PartKey(s)]; !seen {
			parts, _ := p.Reach(s, func(n string) bool { return owned[PartKey(n)] != "" }, nil)
			maps.Copy(owned, parts)
		}
	}
	known := true
	keep := func(source string) {
		if _, seen := kept[PartKey(source)]; seen || !known {
			return
		}
		parts, complete := p.Reach(source, func(n string) bool { return kept[PartKey(n)] != "" }, nil)
		known = complete
		maps.Copy(kept, parts)
	}
	keep("/")
	for _, n := range p.Names() {
		if owned[PartKey(n)] == "" && p.Has(RelsName(n)) {
			keep(n)
		}
	}
	if !known {
		return nil
	}
	var out []string
	for _, k := range slices.Sorted(maps.Keys(owned)) {
		if kept[k] == "" {
			out = append(out, owned[k])
		}
	}
	return out
}
