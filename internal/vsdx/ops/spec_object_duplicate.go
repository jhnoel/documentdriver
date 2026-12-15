package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// ObjectDuplicateSpec is object.duplicate: copy an object (a group
// with its children) on the same page, in front of the original, with
// new IDs, then move the copy by dx, dy, as pptx's object.duplicate.
type ObjectDuplicateSpec struct {
	At string  `json:"at" doc:"A shape address as read shows it (page0/s1), or $name: a shape, group, connector or picture."`
	As string  `json:"as,omitempty" plan:"optional" doc:"A name for the copy; later operations write $name for it."`
	DX float64 `json:"dx" plan:"optional" default:"0" doc:"Moves the copy by this much, in points or the plan's units, as object.move's dx (0: the copy lies on the original)."`
	DY float64 `json:"dy" plan:"optional" default:"0" doc:"Moves the copy by this much, in points or the plan's units, y down, as object.move's dy."`
}

// DecodePlan implements cli.PlanDecoder for object.duplicate.
func (s *ObjectDuplicateSpec) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	decodeFields(v, path, d, []planField{
		{Name: "at", Required: true, Decode: func(mv *cli.Value, fp string, dd *cli.Decoder) { dd.Value(mv, fp, &s.At) }},
		{Name: "as", Decode: func(mv *cli.Value, fp string, dd *cli.Decoder) { dd.Value(mv, fp, &s.As) }},
		{Name: "dx", Decode: func(mv *cli.Value, fp string, dd *cli.Decoder) { dd.Value(mv, fp, &s.DX) }},
		{Name: "dy", Decode: func(mv *cli.Value, fp string, dd *cli.Decoder) { dd.Value(mv, fp, &s.DY) }},
	})
}

// check reports the first rule object.duplicate breaks: its message
// and its field relative to the operation, or false.
func (s *ObjectDuplicateSpec) check() (string, string, bool) {
	if msg, field, bad := needAddress(s.At, "at", "a shape address", vsd.KindShape); bad {
		return msg, field, true
	}
	if s.As != "" && !cli.ValidAlias(s.As) {
		return objectDuplicateRules[1], "as", true
	}
	return "", "", false
}

// objectDuplicateRules are object.duplicate's document-independent
// checks, in the order its check returns them.
var objectDuplicateRules = []string{
	"at must be a shape address or $name",
	"as must match [A-Za-z_][A-Za-z0-9_]*",
}

// objectDuplicateRefuses are object.duplicate's document-dependent
// refusals, one per line.
var objectDuplicateRefuses = []string{
	"masters and stencils: a master shape or a shape in a stencil cannot be edited",
	"containers/lists/callouts and their members (User.msvStructureType, Relationships), the copied shape or any shape inside it",
	"a sub-shape a master instance inherits: duplicate the instance",
	"an OLE object or ink (a Foreign shape that is not a picture), the copied shape or any shape inside it",
	"a copied shape whose ID another shape on the page shares: references to it are ambiguous",
	"a formula in the copy that names another shape by its name, not Sheet.N!: it cannot follow the copy",
	"glue from a copied shape to a shape outside the copy by a cell other than a connector's begin or end (a control handle)",
	"a page whose highest shape ID, held or named, leaves too few above it for the copy and everything inside it (new IDs are above every ID the page holds or names, to 4294967295)",
	"with dx or dy, the refusals of object.move on the copy (scaled-page geometry, formula-bound cells)",
}

// init registers the help data of object.duplicate.
func init() {
	registerHelp("object.duplicate", objectDuplicateRules, objectDuplicateRefuses)
}
