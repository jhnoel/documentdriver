package read

import (
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// TestGroupByMaster: --group lists the cells of two masters with one si
// as two groups, each with its own formula, and as one where the second
// holds the formula of the first.
func TestGroupByMaster(t *testing.T) {
	rows := `<row r="1"><c r="A1"><f t="shared" ref="A1:A2" si="0">C1*2</f></c></row><row r="2"><c r="A2"><f t="shared" si="0"/></c></row>` +
		`<row r="3"><c r="A3"><f t="shared" ref="A3:A4" si="0">D9+5</f></c></row><row r="4"><c r="A4"><f t="shared" si="0"/></c></row>`
	rows += `<row r="5"><c r="A5"><f t="shared" si="0">D11+5</f></c></row>`
	input := fx{sheets: []fxSheet{{name: "G", rows: rows}}}.zip(t)
	res := readCells(t, input, CellsRequest{Sheet: "sheet:G", View: model.ViewFormulas, Group: true, Limit: DefaultLimit})
	want := []Group{{At: "G!A1:A2", F: "=C1*2"}, {At: "G!A3:A5", F: "=D9+5"}}
	if !reflect.DeepEqual(res.Groups, want) {
		t.Errorf("groups %+v, want %+v", res.Groups, want)
	}
}
