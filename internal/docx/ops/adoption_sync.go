package ops

import (
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// syncAdoption keeps a tail deletion's adoption true after the paragraph
// properties of p, a paragraph of part, changed: when the author's
// deletion of the paragraphs after p took p's mark (revise.AdoptedBy),
// accepting it leaves p's content under the properties the deleted tail
// adopted, so the tail adopts p's again. Otherwise it does nothing.
func (env *Env) syncAdoption(part string, p *tree.Node) error {
	tail := env.Rev.AdoptedBy(p)
	if tail == nil {
		return nil
	}
	h, err := env.WS.Core().Range(part, "the deleted paragraphs after the target", p, tail)
	if err != nil {
		return err
	}
	_, err = env.Rev.AdoptProperties(h, tail, p)
	return err
}
