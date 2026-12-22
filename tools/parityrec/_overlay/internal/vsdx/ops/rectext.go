package ops

import (
	"reflect"

	"github.com/jhnoel/documentdriver/internal/ddrec"
)

// RecText is the plan's text.
func (p *Plan) RecText() []byte {
	if t := ddrec.PlanText(p); t != nil {
		return t
	}
	var names []string
	var specs []any
	for _, s := range p.Ops {
		n := ""
		for _, d := range Ops {
			if reflect.TypeOf(d.New()) == reflect.TypeOf(s) {
				n = d.Name
			}
		}
		names = append(names, n)
		specs = append(specs, s)
	}
	extra := ""
	if p.Units != "" {
		extra = `"units":"` + p.Units + `",`
	}
	return ddrec.Encode(p.Base, extra, names, specs)
}
