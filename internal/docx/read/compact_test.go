package read

import (
	"reflect"
	"testing"
)

// TestSelectionPairs checks addresses, order, whitespace and the final
// selection space across all three revision views.
func TestSelectionPairs(t *testing.T) {
	b := docOnly(t, `<w:p w14:paraId="0000000A"><w:r><w:t>α</w:t><w:tab/></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:br/></w:r></w:p>`)
	for _, v := range []string{"markup", "final", "original"} {
		got, err := Read(b, "document", v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		pairs := got.Value["selections"].(Object)["paragraphs"].([]any)
		if len(pairs) != 2 {
			t.Fatal(pairs)
		}
		if !reflect.DeepEqual(pairs, []any{[]any{"0000000A", "α\t"}, []any{"0000000B", "\n"}}) {
			t.Fatal(pairs)
		}
	}
}

// TestShareCellProperties checks interning without merging different cells.
func TestShareCellProperties(t *testing.T) {
	var cells []any
	for i := range 6 {
		cells = append(cells, Object{"grid_column": i + 1, "properties": Object{"tcW": Object{"w": "1200", "type": "dxa"}, "shd": Object{}}})
	}
	cells = append(cells, Object{"grid_column": 7, "properties": Object{"tcW": Object{"w": "1201"}}})
	value := Object{"tables": []any{Object{"rows": []any{Object{"cells": cells}}}}}
	if err := shareCellProperties(value); err != nil {
		t.Fatal(err)
	}
	if len(value["cell_properties"].([]any)) != 1 || cells[5].(Object)["properties"] != int64(0) || cells[6].(Object)["properties"] == int64(0) {
		t.Fatal(value)
	}
}
