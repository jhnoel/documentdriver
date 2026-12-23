package cli

import (
	"reflect"
	"strings"
	"testing"
)

// nestedEdit is an object a test plan lists.
type nestedEdit struct {
	Select string  `json:"select"`
	With   string  `json:"with" doc:"Replacement text."`
	Count  *uint32 `json:"count" default:"null"`
}

// nestedBox is an object a test plan holds.
type nestedBox struct {
	Width int `json:"width"`
}

// nestedLoop refers to itself, so the walk must stop.
type nestedLoop struct {
	Next []nestedLoop `json:"next"`
}

// nestedOwnForm decodes itself, so its Go fields are not plan fields.
type nestedOwnForm struct {
	Hidden string `json:"hidden"`
}

// DecodePlan makes nestedOwnForm a PlanDecoder.
func (*nestedOwnForm) DecodePlan(*Value, string, *Decoder) {}

// nestedSpec is a test operation with object fields.
type nestedSpec struct {
	Own   nestedOwnForm `json:"own"`
	Edits []nestedEdit  `json:"edits"`
	Box   *nestedBox    `json:"box" default:"null"`
	Loop  []nestedLoop  `json:"loop" default:"null"`
	Name  string        `json:"name"`
}

func TestOpHelpListsNestedFields(t *testing.T) {
	op := OpDoc{Name: "t.op", Fields: FieldDocs(reflect.TypeFor[nestedSpec](), nil)}
	got := OpHelp(op)
	for _, want := range []string{
		"  edits              list of object, required\n",
		"    edits[].select   string, required\n",
		"    edits[].with     string, required. Replacement text.\n",
		"    edits[].count    integer, optional\n",
		"  box                object, optional\n",
		"    box.width        integer, required\n",
		"    loop[].next      list of object, required\n",
		"  name               string, required\n",
	} {
		if !strings.Contains(got, want) {
			t.Errorf("OpHelp lacks %q:\n%s", want, got)
		}
	}
	if strings.Contains(got, "own.hidden") {
		t.Errorf("OpHelp lists the Go fields of a type with its own wire form:\n%s", got)
	}
	if strings.Contains(got, "loop[].next[].next") {
		t.Errorf("OpHelp walks a self-referring type:\n%s", got)
	}
	// help ops stays one line per operation: nested fields are not listed there.
	if ops := OpsHelp("t", "", []OpDoc{op}); strings.Contains(ops, "select") {
		t.Errorf("OpsHelp lists nested fields:\n%s", ops)
	}
}

// sameBoxes is a test operation with two objects of the same fields.
type sameBoxes struct {
	Top struct {
		Style string `json:"style" doc:"The style of the top."`
		Width int    `json:"width"`
	} `json:"top"`
	Low struct {
		Style string `json:"style" doc:"The style of the top."`
		Width int    `json:"width"`
	} `json:"low" doc:"The low edge."`
	Mid struct {
		Style string `json:"style" doc:"The style of the mid."`
		Width int    `json:"width"`
	} `json:"mid"`
}

// TestOpHelpPrintsABlockOnce checks that an object with the fields of one
// before it refers to that one, that one with other texts does not, and
// that the example stands before the fields.
func TestOpHelpPrintsABlockOnce(t *testing.T) {
	op := OpDoc{Name: "t.op", Fields: FieldDocs(reflect.TypeFor[sameBoxes](), nil),
		Example: Example("{\"op\": \"t.opt\"}\n{\"op\": \"t.op\", \"low\": 1}\n", "t.op")}
	want := `t.op

example:
  {"op": "t.op", "low": 1}

fields:
  top                object, required
    top.style        string, required. The style of the top.
    top.width        integer, required
  low                object, required. The low edge. Its fields are those of top.
  mid                object, required
    mid.style        string, required. The style of the mid.
    mid.width        integer, required
`
	if got := OpHelp(op); got != want {
		t.Errorf("OpHelp = %s\nwant %s", got, want)
	}
}
