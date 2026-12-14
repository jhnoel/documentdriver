package ops

import (
	"strconv"
	"strings"
	"unicode"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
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
// an address outside linkAddressOK and a text with a control
// character are invalid_operation faults at the member, all reported
// together.
func decodeHyperlinks(v *cli.Value, path string, d *cli.Decoder) *[]HyperlinkSpec {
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
				decodeLinkText(m.Value, fp, d, &h.Address)
				if !linkAddressOK(h.Address) {
					e := cli.Errorf(cli.CodeInvalidOperation, fp, "address %q: unsupported hyperlink address", h.Address)
					e.Hint = "a URL with scheme http, https, mailto or tel, or a file path"
					d.Add(e, m.Value)
				}
			case "sub_address":
				decodeLinkText(m.Value, fp, d, &h.SubAddress)
			case "description":
				decodeLinkText(m.Value, fp, d, &h.Description)
			case "extra_info":
				decodeLinkText(m.Value, fp, d, &h.ExtraInfo)
			case "frame":
				decodeLinkText(m.Value, fp, d, &h.Frame)
			case "sort_key":
				decodeLinkText(m.Value, fp, d, &h.SortKey)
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

// decodeLinkText decodes one text member of a hyperlink into dst: a
// string with no control character (invalid_operation otherwise, as
// XML cannot store most of them and a link must not hide them).
func decodeLinkText(v *cli.Value, path string, d *cli.Decoder, dst *string) {
	n := len(d.Errs())
	d.Value(v, path, dst)
	if len(d.Errs()) > n {
		return
	}
	if strings.ContainsFunc(*dst, unicode.IsControl) {
		d.Add(cli.Errorf(cli.CodeInvalidOperation, path, "%q has a control character", *dst), v)
	}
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

// linkAddressOK reports whether s may be stored as a hyperlink's
// Address: empty; a URL whose scheme is http, https, mailto or tel
// (the schemes docx's html input takes, internal/docx/html.SafeURL,
// which vsdx may not import); or a file path, which has no scheme
// (relative, rooted, or UNC \\server\share) or is a Windows drive
// letter path (C:\ or C:/). Any other scheme (javascript:, file:,
// data:, vbscript:, ...) and a control character are refused. A
// scheme is RFC 3986's: a letter, then letters, digits, +, - or .,
// before the first colon; text before a colon that is not one (a
// path segment) is no scheme.
func linkAddressOK(s string) bool {
	if strings.ContainsFunc(s, unicode.IsControl) {
		return false
	}
	t := strings.TrimSpace(s)
	colon := strings.IndexByte(t, ':')
	if colon < 0 {
		return true
	}
	scheme := t[:colon]
	if !linkScheme(scheme) {
		return true
	}
	if len(scheme) == 1 {
		rest := t[colon+1:]
		return strings.HasPrefix(rest, `\`) || strings.HasPrefix(rest, "/")
	}
	switch ascii.Lower(scheme) {
	case "http", "https", "mailto", "tel":
		return true
	}
	return false
}

// linkScheme reports whether s has the form of a URL scheme (RFC 3986
// section 3.1): an ASCII letter, then ASCII letters, digits, +, - or ..
func linkScheme(s string) bool {
	if s == "" || !ascii.IsAlpha(rune(s[0])) {
		return false
	}
	for _, c := range s[1:] {
		if !ascii.IsAlnum(c) && c != '+' && c != '-' && c != '.' {
			return false
		}
	}
	return true
}
