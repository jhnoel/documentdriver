package text

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// ParaKeys returns a key for each paragraph of body, equal for two
// paragraphs that show the same HTML; none for a nil body. The key of a
// paragraph with an equation is "": its HTML names the equation by its
// number in the body, which an edit changes. A field, which shows its text
// too, is keyed by that text.
func ParaKeys(body *tree.Node, ctx Ctx) []string {
	if body == nil {
		return nil
	}
	var out []string
	for _, p := range ReadBodyWith(body, ctx).Paras {
		key := ""
		if !slices.ContainsFunc(p.Runs, Run.eq) {
			for i, r := range p.Runs {
				if r.fld() {
					p.Runs[i] = Run{Text: "\uFFFC" + r.Text, Fmt: r.Fmt}
				}
			}
			key = paraKey(p)
		}
		out = append(out, key)
	}
	return out
}

// Moves returns, for each paragraph of olds (ParaKeys before an edit),
// its index among news (after it), -1 where that is not certain: the
// paragraph is not kept as it was, it has an equation (the key ""), or
// paragraphs that show the same were added or left out, so that which of
// them it is cannot be told.
func Moves(olds, news []string) []int {
	kept := lcs(olds, news)
	was, is, held := map[string]int{}, map[string]int{}, map[string]int{}
	for _, k := range olds {
		was[k]++
	}
	for _, k := range news {
		is[k]++
	}
	for _, m := range kept {
		held[olds[m[0]]]++
	}
	out := make([]int, len(olds))
	for i := range out {
		out[i] = -1
	}
	for _, m := range kept {
		if k := olds[m[0]]; k != "" && was[k] == is[k] && was[k] == held[k] {
			out[m[0]] = m[1]
		}
	}
	return out
}
