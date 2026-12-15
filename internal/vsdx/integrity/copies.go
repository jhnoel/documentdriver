package integrity

import (
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// ShapeRef names a shape by its part and its ID: the key that pairs a
// copy with its source across the input and the output, whose page
// addresses come from different readings of the drawing.
type ShapeRef struct {
	Part string
	ID   uint32
}

// Carried is a finding of the output on a shape the plan made as a copy
// that the copy's source held in the input: the input's defect carried
// into the copy (contract §10), not one the tool introduced. Source is
// the source's address as the input's finding gives it.
type Carried struct {
	Finding
	Source string
}

// Gate sorts the findings of output on the changed parts against the
// findings of input. copies maps each shape the plan made as a copy to
// the input shape it came from (copies of copies already followed to
// the input). A finding of a copy is carried when the copy holds that
// kind no more often than its source held it in the input; otherwise
// every finding of that kind on the copy is introduced. Any other
// finding is introduced unless input has it exactly (kind, part,
// address and detail). Findings on parts the plan did not change are
// neither.
func Gate(input, output []Finding, changed []string, copies map[ShapeRef]ShapeRef) (introduced []Finding, carried []Carried) {
	inChanged := make(map[string]bool, len(changed))
	for _, part := range changed {
		inChanged[opc.PartKey(part)] = true
	}
	known := make(map[Finding]bool, len(input))
	budget := map[kindAt]int{}
	sourceAt := map[kindAt]string{}
	for _, f := range input {
		known[f] = true
		if r, ok := shapeRef(f); ok {
			k := kindAt{f.Kind, r}
			budget[k]++
			if _, seen := sourceAt[k]; !seen {
				sourceAt[k] = f.At
			}
		}
	}
	held := map[kindAt]int{}
	for _, f := range output {
		if !inChanged[opc.PartKey(f.Part)] {
			continue
		}
		if r, ok := shapeRef(f); ok {
			if _, isCopy := copies[r]; isCopy {
				held[kindAt{f.Kind, r}]++
			}
		}
	}
	for _, f := range output {
		if !inChanged[opc.PartKey(f.Part)] {
			continue
		}
		r, ok := shapeRef(f)
		src, isCopy := copies[r]
		if !ok || !isCopy {
			if !known[f] {
				introduced = append(introduced, f)
			}
			continue
		}
		sk := kindAt{f.Kind, src}
		if held[kindAt{f.Kind, r}] > budget[sk] {
			introduced = append(introduced, f)
			continue
		}
		carried = append(carried, Carried{Finding: f, Source: sourceAt[sk]})
	}
	return introduced, carried
}

// kindAt keys a finding kind on one shape.
type kindAt struct {
	kind  string
	shape ShapeRef
}

// shapeRef returns the shape finding f is located at, by part key and
// ID, or false when its address is not a page shape's.
func shapeRef(f Finding) (ShapeRef, bool) {
	a, err := vsd.Parse(f.At)
	if err != nil || a.Kind != vsd.KindShape || a.InMaster {
		return ShapeRef{}, false
	}
	return ShapeRef{Part: opc.PartKey(f.Part), ID: a.Shape}, true
}
