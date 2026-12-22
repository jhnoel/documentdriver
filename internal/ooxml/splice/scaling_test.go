package splice_test

import (
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
)

// Many replacements in a part with as many declarations cost what they
// hold, not their product.
func TestScalingReplacementsAndDeclarations(t *testing.T) {
	const depth = 200 // elements the declarations are on
	setup := func(n int) (func() error, error) {
		var b strings.Builder
		b.WriteString(`<a xmlns:long="` + strings.Repeat("u", 100*n) + `">`)
		for i := range n {
			if i%(n/depth) == 0 {
				b.WriteString("<b")
			}
			fmt.Fprintf(&b, ` xmlns:p%d="u%d"`, i, i)
			if (i+1)%(n/depth) == 0 {
				b.WriteString(">")
			}
		}
		start := b.Len()
		b.WriteString(strings.Repeat("<c/>", n) + strings.Repeat("</b>", depth) + "</a>")
		orig := b.String()
		return func() error {
			p := splice.New(orig)
			for i := range n {
				if err := p.Replace(start+4*i, start+4*i+4, fmt.Sprintf(`<p%d:c long:a=""/>`, i)); err != nil {
					return err
				}
			}
			return p.Check()
		}, nil
	}
	laws.Scales(t, "splice replacements", setup)
}
