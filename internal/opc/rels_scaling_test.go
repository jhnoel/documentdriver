package opc_test

import (
	"fmt"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestScalingHyperlinkTo: looking up and adding n links to different
// targets, as an operation does for each new link, costs at most linearly
// more for four times the links.
func TestScalingHyperlinkTo(t *testing.T) {
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	laws.Scales(t, "opc HyperlinkTo", func(n int) (func() error, error) {
		return func() error {
			p, err := opc.OpenBytes(b, opc.Limits{})
			if err != nil {
				return err
			}
			defer p.Close() //nolint:errcheck // a package in memory
			r, err := p.Rels("/")
			if err != nil {
				return err
			}
			for i := range n {
				target := fmt.Sprintf("https://example.com/%d", i)
				if id := r.HyperlinkTo(target); id != "" {
					return fmt.Errorf("%s is %s before it is added", target, id)
				}
				if _, err := r.Add(ctypes.RelHyperlink, target, true); err != nil {
					return err
				}
			}
			return nil
		}, nil
	})
}
