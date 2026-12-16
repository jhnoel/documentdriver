package ops

import (
	"reflect"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// ParagraphTargets retains the input shape for canonical JSON and diagnostics.
type ParagraphTargets struct {
	Items []ParagraphAddress
	List  bool
	// Origins maps expanded aliases back to their original array indices.
	Origins []int
}

// OneParagraph addresses a single paragraph using the scalar syntax.
func OneParagraph(at ParagraphAddress) ParagraphTargets {
	return ParagraphTargets{Items: []ParagraphAddress{at}}
}

// DecodePlan reads one paragraph address or a nonempty list.
func (a *ParagraphTargets) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if v.Kind == cli.Array {
		a.List = true
		if len(v.Items) == 0 {
			bad(d, v, path, "at requires at least one paragraph")
			return
		}
		d.Value(v, path, &a.Items)
		return
	}
	var id ParagraphAddress
	id.DecodePlan(v, path, d)
	*a = OneParagraph(id)
}

// encodeJSON preserves the distinction between one address and a list of one.
func (a ParagraphTargets) encodeJSON() *value {
	if a.List || len(a.Items) != 1 {
		return encodeValue(reflect.ValueOf(a.Items))
	}
	return &value{kind: kString, s: string(a.Items[0])}
}
