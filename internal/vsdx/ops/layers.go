package ops

import (
	"strings"
	"unicode"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// LayerSpec is one layer of page.set's layers, in read's form
// (docs/contract.md §3, Layers): id as read shows it (taken and not
// used: a layer is matched by index), the index of an existing layer
// (absent for a new layer), and the members to set (nil keeps the
// stored value on an existing layer; on a new one Visible and Print
// default to true and Lock to false, as Visio adds a layer), and the
// layer's colour (nil keeps it; a new layer has none).
type LayerSpec struct {
	ID                   string
	Index                *int
	Name                 *string
	Visible, Print, Lock *bool
	Color                *LayerColorSpec
}

// LayerColorSpec is a layer's colour in page.set's layers: None
// ("none") stores Color 255, a layer with no colour, whose shapes keep
// their own; otherwise Hex (#RRGGBB, upper case) with Transparency in
// percent, 0 to 100 (0 when not given).
type LayerColorSpec struct {
	None         bool
	Hex          string
	Transparency float64
}

// layerFields are the members a layer object takes, for the
// unknown-field hint.
var layerFields = []string{"id", "name", "index", "visible", "print", "lock", "color"}

// decodeLayers decodes page.set's layers: an array (possibly empty)
// of layer objects. A value of another form, an item that is not an
// object, an unknown member and a member of the wrong type are
// invalid_plan faults; an empty name or one with a control
// character, a negative index, an index given twice and a new layer
// (no index) without a name are invalid_operation faults at the
// member, all reported together.
func decodeLayers(v *cli.Value, path string, d *cli.Decoder) *[]LayerSpec {
	if v.Kind != cli.Array {
		d.Fail(cli.CodeInvalidPlan, path, v, "expected an array of layer objects, found %s", v.Kind)
		return nil
	}
	out := make([]LayerSpec, len(v.Items))
	seen := map[int]bool{}
	for i, item := range v.Items {
		ip := cli.Index(path, i)
		l := &out[i]
		if item.Kind != cli.Object {
			d.Fail(cli.CodeInvalidPlan, ip, item, "expected a layer object, found %s", item.Kind)
			continue
		}
		for _, m := range item.Members {
			fp := cli.Join(ip, m.Key)
			n := len(d.Errs())
			switch m.Key {
			case "id":
				d.Value(m.Value, fp, &l.ID)
			case "name":
				d.Value(m.Value, fp, &l.Name)
				if len(d.Errs()) == n && d.XMLText(m.Value, fp, m.Key) && *l.Name != "" && !layerNameOK(*l.Name) {
					d.Add(cli.Errorf(cli.CodeInvalidOperation, fp, "layer name %q: want a non-empty name with no control character", *l.Name), m.Value)
				}
			case "index":
				d.Value(m.Value, fp, &l.Index)
				if len(d.Errs()) > n {
					break
				}
				switch {
				case *l.Index < 0:
					d.Add(cli.Errorf(cli.CodeInvalidOperation, fp, "index %d: a layer index is 0 or more", *l.Index), m.Value)
				case seen[*l.Index]:
					d.Add(cli.Errorf(cli.CodeInvalidOperation, fp, "layer index %d is given twice", *l.Index), m.Value)
				}
				seen[*l.Index] = true
			case "visible":
				d.Value(m.Value, fp, &l.Visible)
			case "print":
				d.Value(m.Value, fp, &l.Print)
			case "lock":
				d.Value(m.Value, fp, &l.Lock)
			case "color":
				l.Color = decodeLayerColor(m.Value, fp, d)
			default:
				e := cli.Errorf(cli.CodeInvalidPlan, fp, "unknown field %q", m.Key)
				e.Hint = d.FieldsHint(m.Key, layerFields...)
				d.Add(e, m.Value)
			}
		}
		switch {
		case l.Index == nil && l.Name == nil:
			d.Add(cli.Errorf(cli.CodeInvalidOperation, ip, "a new layer (no index) needs a name"), item)
		case l.Index == nil && *l.Name == "":
			// An existing layer may keep an empty stored name (read
			// shows it); setPageLayers refuses giving one.
			d.Add(cli.Errorf(cli.CodeInvalidOperation, cli.Join(ip, "name"), "layer name %q: want a non-empty name with no control character", *l.Name), item)
		}
	}
	return &out
}

// decodeLayerColor decodes a layer's color at path: "none", a string
// "#RRGGBB", or {"hex": "#RRGGBB", "transparency": percent}. Another
// JSON kind, an unknown member or a missing hex is an invalid_plan
// fault; a hex that is not #RRGGBB, another string, and a
// transparency that is not from 0 to 100 are invalid_operation faults
// at the member. It returns nil after a fault.
func decodeLayerColor(v *cli.Value, path string, d *cli.Decoder) *LayerColorSpec {
	switch v.Kind {
	case cli.String:
		if v.Str == "none" {
			return &LayerColorSpec{None: true}
		}
		hex, ok := checkFillHex(v.Str, path, v, d)
		if !ok {
			return nil
		}
		return &LayerColorSpec{Hex: hex}
	case cli.Object:
	default:
		d.Fail(cli.CodeInvalidPlan, path, v, "expected \"none\", a string #RRGGBB or an object, found %s", v.Kind)
		return nil
	}
	out := &LayerColorSpec{}
	seenHex, n := false, len(d.Errs())
	for _, m := range v.Members {
		mp := cli.Join(path, m.Key)
		switch m.Key {
		case "hex":
			seenHex = true
			var hex string
			k := len(d.Errs())
			d.Value(m.Value, mp, &hex)
			if len(d.Errs()) == k {
				out.Hex, _ = checkFillHex(hex, mp, m.Value, d)
			}
		case "transparency":
			k := len(d.Errs())
			d.Value(m.Value, mp, &out.Transparency)
			if len(d.Errs()) == k && !(out.Transparency >= 0 && out.Transparency <= 100) {
				d.Add(cli.Errorf(cli.CodeInvalidOperation, mp, "transparency %v: want a percent from 0 to 100", out.Transparency), m.Value)
			}
		default:
			e := cli.Errorf(cli.CodeInvalidPlan, mp, "unknown field %q", m.Key)
			e.Hint = d.FieldsHint(m.Key, "hex", "transparency")
			d.Add(e, m.Value)
		}
	}
	if !seenHex {
		d.Fail(cli.CodeInvalidPlan, cli.Join(path, "hex"), v, "missing field %q", "hex")
	}
	if len(d.Errs()) > n {
		return nil
	}
	return out
}

// layerNameOK reports whether s may be stored as a layer's Name: not
// empty, and no control character (XML cannot store most of them, and
// a layer address must not hide them).
func layerNameOK(s string) bool {
	return s != "" && !strings.ContainsFunc(s, unicode.IsControl)
}

// decodeLayerMembers decodes object.set's and object.add's layers: an
// array (possibly empty) of layer addresses as read shows them
// (page0/layer:Connector, or $name/layer:Connector). A value of
// another form and an item that is not a string are invalid_plan
// faults; an item that is not a layer address and an address given
// twice, and one holding a character XML cannot store, are
// invalid_operation faults at the item.
func decodeLayerMembers(v *cli.Value, path string, d *cli.Decoder) *[]string {
	if v.Kind != cli.Array {
		d.Fail(cli.CodeInvalidPlan, path, v, "expected an array of layer addresses, found %s", v.Kind)
		return nil
	}
	out := make([]string, len(v.Items))
	seen := map[string]bool{}
	for i, item := range v.Items {
		ip := cli.Index(path, i)
		n := len(d.Errs())
		d.Value(item, ip, &out[i])
		if len(d.Errs()) > n {
			continue
		}
		// A character XML cannot store names no layer of any
		// document: a malformed address, refused with the plan
		// (ruling D4), not a layer the run fails to find.
		if !d.XMLText(item, ip, "layer address") {
			continue
		}
		if !layerAddressOK(out[i]) {
			e := cli.Errorf(cli.CodeInvalidOperation, ip, "%q is not a layer address", out[i])
			e.Hint = "a layer as read shows it in layers: " + vsd.LayerID("page0", "Connector") + ", or " + vsd.LayerID("$name", "Connector")
			d.Add(e, item)
			continue
		}
		if seen[out[i]] {
			d.Add(cli.Errorf(cli.CodeInvalidOperation, ip, "layer %s is given twice", out[i]), item)
		}
		seen[out[i]] = true
	}
	return &out
}

// layerAddressOK reports whether s has the form of a layer address: a
// page layer (vsd.Parse gives KindLayer), or a $name alias followed by
// /layer:<name>.
func layerAddressOK(s string) bool {
	if _, suffix, ok := splitAlias(s); ok {
		// What follows the alias is checked as it would follow a page.
		s = "page0" + suffix
	}
	a, err := vsd.Parse(s)
	return err == nil && a.Kind == vsd.KindLayer
}
