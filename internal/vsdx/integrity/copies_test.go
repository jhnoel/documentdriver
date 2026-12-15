package integrity

import (
	"reflect"
	"testing"
)

// TestGateCopies holds the copy budget of Gate (ruling C17): a copy may
// hold each kind its source held in the input, as often and no more; a
// finding at the same address on a shape that is not a copy is judged
// by exact match; findings on unchanged parts are ignored.
func TestGateCopies(t *testing.T) {
	const part = "/visio/pages/page1.xml"
	style := func(at, attr string) Finding {
		return Finding{Kind: "unresolved-style", Part: part, At: at, Detail: at + " has " + attr + " 77, which names no style sheet"}
	}
	master := Finding{Kind: "unresolved-master", Part: part, At: "page0/s11", Detail: "page0/s11 has Master 99, which names no master"}
	input := []Finding{style("page0/s1", "LineStyle")}
	copies := map[ShapeRef]ShapeRef{{Part: part, ID: 11}: {Part: part, ID: 1}}
	for _, tc := range []struct {
		name        string
		output      []Finding
		changed     []string
		copies      map[ShapeRef]ShapeRef
		introduced  []Finding
		carriedFrom []string
	}{
		{"the copy holds its source's finding", []Finding{style("page0/s1", "LineStyle"), style("page0/s11", "LineStyle")}, []string{part}, copies, nil, []string{"page0/s1"}},
		{"one more of the kind", []Finding{style("page0/s11", "LineStyle"), style("page0/s11", "FillStyle")}, []string{part}, copies,
			[]Finding{style("page0/s11", "LineStyle"), style("page0/s11", "FillStyle")}, nil},
		{"a kind the source lacks", []Finding{style("page0/s11", "LineStyle"), master}, []string{part}, copies, []Finding{master}, []string{"page0/s1"}},
		{"not a copy", []Finding{style("page0/s11", "LineStyle")}, []string{part}, nil, []Finding{style("page0/s11", "LineStyle")}, nil},
		{"an unchanged part", []Finding{style("page0/s11", "LineStyle")}, []string{"/visio/pages/page2.xml"}, nil, nil, nil},
	} {
		t.Run(tc.name, func(t *testing.T) {
			introduced, carried := Gate(input, tc.output, tc.changed, tc.copies)
			if !reflect.DeepEqual(introduced, tc.introduced) {
				t.Errorf("introduced %v, want %v", introduced, tc.introduced)
			}
			var from []string
			for _, c := range carried {
				from = append(from, c.Source)
			}
			if !reflect.DeepEqual(from, tc.carriedFrom) {
				t.Errorf("carried from %v, want %v", from, tc.carriedFrom)
			}
		})
	}
}
