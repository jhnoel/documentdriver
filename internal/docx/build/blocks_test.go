package build

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// spanningTables is the items of one table for each of sizes, with that
// many rows of one cell spanning to the table's end: rows*(rows+1)/2
// cells.
func spanningTables(sizes ...int) []html.Item {
	token := func(name string, a html.TableAttrs) html.Item {
		return html.Item{Kind: html.ItemStruct, Struct: name, Table: &a}
	}
	var out []html.Item
	for _, rows := range sizes {
		out = append(out, token("table", html.TableAttrs{}))
		for range rows {
			out = append(out, token("tr", html.TableAttrs{}),
				token("td", html.TableAttrs{Rowspan: html.Opt[string]{V: "65534", OK: true}}),
				token("/td", html.TableAttrs{}), token("/tr", html.TableAttrs{}))
		}
		out = append(out, token("/table", html.TableAttrs{}))
	}
	return out
}

// TestTableCellLimit: the tables of one HTML have at most maxTableCells
// cells together, where a cell counts once for each row it covers.
func TestTableCellLimit(t *testing.T) {
	if b, err := Blocks(spanningTables(1000, 900)); err != nil || len(b) != 2 { // 905950
		t.Errorf("905950 cells: %d blocks, %v", len(b), err)
	}
	want := "the tables have more than 1000000 cells, counting a cell in every row its rowspan covers"
	for _, sizes := range [][]int{{1414}, {1000, 1000}} {
		if _, err := Blocks(spanningTables(sizes...)); err == nil || err.Error() != want || !errors.Is(err, ErrContent) {
			t.Errorf("%v: %v", sizes, err)
		}
	}
}
