package ops

import "github.com/jhnoel/documentdriver/internal/ddrec"

// RecText is the plan's text.
func (p *Plan) RecText() []byte {
	if t := ddrec.PlanText(p); t != nil {
		return t
	}
	var names []string
	var specs []any
	for _, o := range p.Ops {
		names = append(names, o.Name)
		specs = append(specs, o.Spec)
	}
	return ddrec.Encode(p.Base, "", names, specs)
}
