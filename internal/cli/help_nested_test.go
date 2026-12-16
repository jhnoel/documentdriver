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
