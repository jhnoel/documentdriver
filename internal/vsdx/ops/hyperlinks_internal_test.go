package ops

import (
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestLinkAddressOK checks the hyperlink address rule row by row:
// http, https, mailto and tel URLs (any case) and file paths with no
// scheme, a drive letter or UNC form are taken; every other scheme
// (javascript, vbscript, data, file, ...) and control characters are
// refused.
func TestLinkAddressOK(t *testing.T) {
	for _, tc := range []struct {
		in   string
		want bool
	}{
		{"", true},
		{"https://example.com/a?b=c", true},
		{"HTTP://EXAMPLE.COM", true},
		{"mailto:someone@example.com", true},
		{"tel:+1-555-0100", true},
		{`..\docs\spec.docx`, true},
		{"docs/spec.vsdx", true},
		{`C:\Users\x\a.vsdx`, true},
		{"c:/x/a.vsdx", true},
		{`\\server\share\a.vsdx`, true},
		{"/abs/path.vsdx", true},
		{"a/b:c.vsdx", true}, // a path segment with a colon: no scheme
		{"#fragment", true},
		{"  https://example.com", true},
		{"javascript:alert(1)", false},
		{"JavaScript:alert(1)", false},
		{"  javascript:alert(1)", false},
		{"vbscript:msgbox", false},
		{"data:text/html,<b>x</b>", false},
		{"file:///etc/passwd", false},
		{"ftp://example.com", false},
		{"C:relative", false}, // a drive letter without a separator
		{"https://example.com/\x01", false},
		{"java\tscript:alert(1)", false},
	} {
		if got := linkAddressOK(tc.in); got != tc.want {
			t.Errorf("linkAddressOK(%q) = %v, want %v", tc.in, got, tc.want)
		}
	}
}

// TestDecodeHyperlinks checks the hyperlinks decoder: every member in
// read's form decodes into the spec, [] is an empty list (not
// absent), and each fault is reported at its member's path with its
// code, all together.
func TestDecodeHyperlinks(t *testing.T) {
	p, errs := ParsePlan([]byte(`{"ops":[
		{"op":"object.set","at":"page0/s1","hyperlinks":[{"name":"Jump","address":"https://example.com","sub_address":"Page-2/Sheet.3","description":"d","extra_info":"x=1","frame":"_blank","sort_key":"k","new_window":true,"default":true,"invisible":true},{}]},
		{"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`))
	if len(errs) != 0 {
		t.Fatalf("ParsePlan: %v", errs)
	}
	got := *p.Ops[0].(*ObjectSetSpec).Hyperlinks
	want := []HyperlinkSpec{
		{Name: "Jump", Address: "https://example.com", SubAddress: "Page-2/Sheet.3", Description: "d", ExtraInfo: "x=1", Frame: "_blank", SortKey: "k", NewWindow: true, Default: true, Invisible: true},
		{},
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("hyperlinks = %+v, want %+v", got, want)
	}
	if h := p.Ops[1].(*ObjectSetSpec).Hyperlinks; h == nil || len(*h) != 0 {
		t.Errorf("hyperlinks [] = %v, want an empty list", h)
	}

	_, errs = ParsePlan([]byte(`{"ops":[
		{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"javascript:alert(1)"},{"name":"Row_1"},{"name":"9x"},{"frame":"a\u0007"},{"bogus":1},{"new_window":"yes"}]},
		{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"hyperlinks":{"address":"https://example.com"}},
		{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"hyperlinks":[{"address":"file:///x"}]}]}`))
	type fault struct{ code, path string }
	var gotFaults []fault
	for _, e := range errs {
		gotFaults = append(gotFaults, fault{e.Code, e.Path})
	}
	wantFaults := []fault{
		{cli.CodeInvalidOperation, "ops[0].hyperlinks[0].address"},
		{cli.CodeInvalidOperation, "ops[0].hyperlinks[1]"}, // Row_1 again: [0]'s default name
		{cli.CodeInvalidOperation, "ops[0].hyperlinks[2].name"},
		{cli.CodeInvalidOperation, "ops[0].hyperlinks[3].frame"},
		{cli.CodeInvalidPlan, "ops[0].hyperlinks[4].bogus"},
		{cli.CodeInvalidPlan, "ops[0].hyperlinks[5].new_window"},
		{cli.CodeInvalidPlan, "ops[1].hyperlinks"},
		{cli.CodeInvalidOperation, "ops[2].hyperlinks[0].address"},
	}
	if !reflect.DeepEqual(gotFaults, wantFaults) {
		t.Errorf("faults = %v, want %v", gotFaults, wantFaults)
	}
}

// TestObjectSetHyperlinksAlone checks that hyperlinks alone is a field
// to set: object.set with only at and hyperlinks passes the rules.
func TestObjectSetHyperlinksAlone(t *testing.T) {
	if _, errs := ParsePlan([]byte(`{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`)); len(errs) != 0 {
		t.Errorf("ParsePlan: %v", errs)
	}
}
