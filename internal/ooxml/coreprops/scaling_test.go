package coreprops

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
)

// TestScalingSet is the shared writer's scaling row: Set replaces the
// title and adds a subject, each n characters, in a part whose
// description holds n characters (n = laws.Small and laws.Large); bytes
// and allocations grow linearly.
func TestScalingSet(t *testing.T) {
	laws.Scales(t, "coreprops Set, values of n characters", func(n int) (func() error, error) {
		body := officeHead + `<dc:title>t</dc:title><dc:description>` + strings.Repeat("d", n) + `</dc:description></cp:coreProperties>`
		v := Values{"title": strings.Repeat("T", n), "subject": strings.Repeat("<", n)}
		return func() error {
			pkg := pkgWith(t, ctypes.RelMetadataCoreProperties, body)
			w := core.New(pkg, core.Format{Units: noUnits{}})
			if _, err := Set(pkg, w, v, noAdd); err != nil {
				return err
			}
			return w.Verify()
		}, nil
	})
}
