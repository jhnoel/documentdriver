package ops

import (
	"strconv"
	"strings"
	"unicode"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/linkurl"
)

// HyperlinkSpec is one hyperlink of object.set's and object.add's
// hyperlinks, in read's form (docs/contract.md §3, Hyperlinks): the
// row name ("" for the default Row_<n>, n its 1-based place in the
// list), the six text cells ("" writes an empty cell) and the three
// boolean cells.
type HyperlinkSpec struct {
	Name                                                        string
	Address, SubAddress, Description, ExtraInfo, Frame, SortKey string
	NewWindow, Default, Invisible                               bool
}

// HelpType names HyperlinkSpec's plan type in help.
func (HyperlinkSpec) HelpType() string { return "object" }

// hyperlinkFields are the members a hyperlink object takes, for the
// unknown-field hint.
var hyperlinkFields = []string{"name", "address", "sub_address", "description", "extra_info", "frame", "sort_key", "new_window", "default", "invisible"}

// decodeHyperlinks decodes a hyperlinks value: an array (possibly
// empty) of hyperlink objects. A value of another form, an item that
// is not an object and an unknown member are invalid_plan faults; a
// name outside the row-name rule, a repeated name (given or default),
// an address outside newAddressOK when isNew (object.add: the shape
// is new, so every address is; object.set judges its addresses when it
// runs, setHyperlinks, rulings R5) and a text with a control character
// or one XML cannot store are invalid_operation faults at the member,
// all reported together.
func decodeHyperlinks(v *cli.Value, path string, d *cli.Decoder, isNew bool) *[]HyperlinkSpec {
	if v.Kind != cli.Array {
		d.Fail(cli.CodeInvalidPlan, path, v, "expected an array of hyperlink objects, found %s", v.Kind)
		return nil
	}
	out := make([]HyperlinkSpec, len(v.Items))
	names := map[string]bool{}
	for i, item := range v.Items {
		ip := cli.Index(path, i)
		h := &out[i]
		if item.Kind != cli.Object {
			d.Fail(cli.CodeInvalidPlan, ip, item, "expected a hyperlink object, found %s", item.Kind)
			continue
		}
		for _, m := range item.Members {
			fp := cli.Join(ip, m.Key)
			switch m.Key {
			case "name":
				d.Value(m.Value, fp, &h.Name)
				if h.Name == "" || !cli.ValidAlias(h.Name) {
					d.Add(cli.Errorf(cli.CodeInvalidOperation, fp, "name %q: want ASCII letters, digits and _, not starting with a digit", h.Name), m.Value)
				}
			case "address":
				if decodeLinkText(m.Value, fp, m.Key, d, &h.Address) && isNew && !newAddressOK(h.Address) {
					d.Add(addressError(fp, h.Address), m.Value)
				}
			case "sub_address":
				decodeLinkText(m.Value, fp, m.Key, d, &h.SubAddress)
			case "description":
				decodeLinkText(m.Value, fp, m.Key, d, &h.Description)
			case "extra_info":
				decodeLinkText(m.Value, fp, m.Key, d, &h.ExtraInfo)
			case "frame":
				decodeLinkText(m.Value, fp, m.Key, d, &h.Frame)
			case "sort_key":
				decodeLinkText(m.Value, fp, m.Key, d, &h.SortKey)
			case "new_window":
				d.Value(m.Value, fp, &h.NewWindow)
			case "default":
				d.Value(m.Value, fp, &h.Default)
			case "invisible":
				d.Value(m.Value, fp, &h.Invisible)
			default:
				e := cli.Errorf(cli.CodeInvalidPlan, fp, "unknown field %q", m.Key)
				e.Hint = "fields: " + strings.Join(hyperlinkFields, ", ")
				d.Add(e, m.Value)
			}
		}
		name := hyperlinkRowName(*h, i)
		if names[name] {
			d.Add(cli.Errorf(cli.CodeInvalidOperation, ip, "hyperlink row %s is given twice", name), item)
		}
		names[name] = true
	}
	return &out
}

// decodeLinkText decodes the text member name of a hyperlink into
// dst: a string with no character XML cannot store
// (cli.Decoder.XMLText, which names the character) and no other
// control character (a link must not hide them), both
// invalid_operation at the member. It reports whether the member is
// free of faults.
func decodeLinkText(v *cli.Value, path, name string, d *cli.Decoder, dst *string) bool {
	n := len(d.Errs())
	d.Value(v, path, dst)
	if len(d.Errs()) > n || !d.XMLText(v, path, name) {
		return false
	}
	if strings.ContainsFunc(*dst, unicode.IsControl) {
		d.Add(cli.Errorf(cli.CodeInvalidOperation, path, "%q has a control character", *dst), v)
		return false
	}
	return true
}

// hyperlinkRowName returns the row name hyperlink h at index i of
// its list is written under: its name, or Row_<i+1>, as Visio names
// the rows it adds.
func hyperlinkRowName(h HyperlinkSpec, i int) string {
	if h.Name != "" {
		return h.Name
	}
	return "Row_" + strconv.Itoa(i+1)
}

// newAddressOK reports whether s may be written as a new hyperlink
// Address: empty (no address), or a target linkurl.Allowed takes (http,
// https, mailto or tel). Any other scheme (javascript:, file:, data:,
// vbscript:, ...), a target with no scheme (a relative, rooted, drive
// or UNC path) and a control character are refused (rulings F3, owner
// decision 2026-12-15). An address a shape already stores is kept
// whatever it is (setHyperlinks).
func newAddressOK(s string) bool { return s == "" || linkurl.Allowed(s) }

// addressError is the fault of a new hyperlink address outside
// newAddressOK, invalid_operation at path.
func addressError(path, address string) *cli.Error {
	e := cli.Errorf(cli.CodeInvalidOperation, path, "address %q: a new hyperlink address must be a URL with scheme http, https, mailto or tel; a file path (relative, drive or UNC) and every other scheme are refused", address)
	e.Hint = "send an address the shape already has as read shows it, or use an http, https, mailto or tel URL"
	return e
}
