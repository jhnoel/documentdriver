package theme

import (
	"fmt"
	"math"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// RGB is a colour's red, green and blue components, 0 to 255.
type RGB [3]uint8

// Hex returns c as Visio stores a colour value, "#RRGGBB" in upper
// case.
func (c RGB) Hex() string {
	return fmt.Sprintf("#%02X%02X%02X", c[0], c[1], c[2])
}

// ParseHex returns the colour of a "#RRGGBB" value (vsd.Color's
// spelling), and false when v is not one.
func ParseHex(v string) (RGB, bool) {
	h, ok := vsd.Color(v)
	if !ok {
		return RGB{}, false
	}
	var c RGB
	for i := range c {
		n, err := strconv.ParseUint(h[1+2*i:3+2*i], 16, 8)
		if err != nil {
			return RGB{}, false
		}
		c[i] = uint8(n)
	}
	return c, true
}

// Lum returns c's luminance in the HSL colour space, 0 to 1: the mean
// of its largest and smallest component (the QuickStyleVariation rule,
// MS-VSDX 2.4.4.278).
func (c RGB) Lum() float64 {
	hi := max(c[0], c[1], c[2])
	lo := min(c[0], c[1], c[2])
	return (float64(hi) + float64(lo)) / 2 / 255
}

// color evaluates DrawingML colour element el (ISO/IEC 29500-1
// 20.1.2.3): srgbClr, a sysClr with lastClr, or a schemeClr naming a
// colour scheme slot (dk1 to folHlink) or phClr, which is ph; nil ph
// makes phClr an error. Its only modifier evaluated is shade, applied
// to the linear-light components (sRGB transfer function, IEC
// 61966-2-1) and rounded, as the corpus's cached values show
// (docs/vsdx-design.md, Theme resolution). Any other modifier, and a
// scheme colour that names another scheme colour, is an error.
func (t *Theme) color(el *tree.Node, ph *RGB) (RGB, error) {
	if el == nil {
		return RGB{}, fmt.Errorf("no colour")
	}
	if el.Space() != vsd.NSDrawingML {
		return RGB{}, fmt.Errorf("colour %s not derived", el.Local())
	}
	var base RGB
	switch el.Local() {
	case "srgbClr":
		v, _ := el.Attr("val")
		c, ok := ParseHex("#" + v)
		if !ok {
			return RGB{}, fmt.Errorf("colour %q not derived", v)
		}
		base = c
	case "sysClr":
		v, ok := el.Attr("lastClr")
		c, okc := ParseHex("#" + v)
		if !ok || !okc {
			return RGB{}, fmt.Errorf("system colour without lastClr not derived")
		}
		base = c
	case "schemeClr":
		v, _ := el.Attr("val")
		switch v {
		case "phClr":
			if ph == nil {
				return RGB{}, fmt.Errorf("phClr outside a style not derived")
			}
			base = *ph
		default:
			slot, ok := t.colors[v]
			if !ok {
				return RGB{}, fmt.Errorf("scheme colour %s not derived", v)
			}
			if slot.Local() == "schemeClr" {
				return RGB{}, fmt.Errorf("scheme colour %s names a scheme colour", v)
			}
			c, err := t.color(slot, nil)
			if err != nil {
				return RGB{}, err
			}
			base = c
		}
	default:
		return RGB{}, fmt.Errorf("colour %s not derived", el.Local())
	}
	return applyMods(base, el)
}

// applyMods applies the modifier children of colour element el to c:
// shade only (ISO/IEC 29500-1 20.1.2.3.31), each in document order;
// any other child is an error naming it.
func applyMods(c RGB, el *tree.Node) (RGB, error) {
	for m := range el.ElementsSeq() {
		if !m.Is(vsd.NSDrawingML, "shade") {
			return RGB{}, fmt.Errorf("colour modifier %s not derived", m.Local())
		}
		v, ok := intAttr(m, "val")
		if !ok || v > 100000 {
			return RGB{}, fmt.Errorf("shade value not derived")
		}
		c = shade(c, float64(v)/100000)
	}
	return c, nil
}

// shade returns c with each component's linear-light value multiplied
// by f (0 to 1), converted back to sRGB and rounded to the nearest
// integer.
func shade(c RGB, f float64) RGB {
	var out RGB
	for i, v := range c {
		lin := toLinear(float64(v)/255) * f
		out[i] = uint8(math.Round(math.Min(255, math.Max(0, fromLinear(lin)*255))))
	}
	return out
}

// toLinear is the sRGB decoding function of IEC 61966-2-1: an sRGB
// component in 0..1 to linear light.
func toLinear(v float64) float64 {
	if v <= 0.04045 {
		return v / 12.92
	}
	return math.Pow((v+0.055)/1.055, 2.4)
}

// fromLinear is the sRGB encoding function of IEC 61966-2-1: linear
// light in 0..1 to an sRGB component.
func fromLinear(v float64) float64 {
	if v <= 0.0031308 {
		return 12.92 * v
	}
	return 1.055*math.Pow(v, 1/2.4) - 0.055
}
