package read

import (
	"bytes"
	"testing"
)

// TestBookReader: each read of a BookReader is what Cells or Comments
// returns for the sheet, notes included, whatever was read before it:
// sheets read twice, a chartsheet, a sheet that does not parse, and
// shared strings that cannot be read.
func TestBookReader(t *testing.T) {
	busy := `<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" s="1"><v>2</v></c><c r="A1"><v>3</v></c></row>`
	f := fx{sstRaw: `<sst><si>`, sheets: []fxSheet{
		{name: "One", rows: busy},
		{name: "Plain", rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
		{name: "Chart", kind: "chartsheet"},
		{name: "Broken", raw: `<worksheet><sheetData><row></sheetData></worksheet>`},
		{name: "Two", rows: busy},
	}}
	data := f.zip(t)
	r := NewBookReader(data, Options{})
	defer r.Close()
	for _, name := range []string{"Plain", "One", "Chart", "Two", "Broken", "Two", "One", "Nope", "Plain"} {
		req := CellsRequest{Sheet: "sheet:" + name, Styles: true}
		want, wantErr := Cells(data, req, Options{})
		got, err := r.Cells(req)
		if (err == nil) != (wantErr == nil) || err != nil && err.Error() != wantErr.Error() {
			t.Fatalf("%s: error %v, want %v", name, err, wantErr)
		}
		if err == nil && !bytes.Equal(encode(t, got), encode(t, want)) {
			t.Errorf("%s: cells\n%s\nwant\n%s", name, encode(t, got), encode(t, want))
		}
		wantC, wantErr := Comments(data, name, Options{})
		gotC, err := r.Comments(name)
		if (err == nil) != (wantErr == nil) {
			t.Fatalf("%s: comments error %v, want %v", name, err, wantErr)
		}
		if err == nil && !bytes.Equal(encode(t, gotC), encode(t, wantC)) {
			t.Errorf("%s: comments\n%s\nwant\n%s", name, encode(t, gotC), encode(t, wantC))
		}
	}
}
