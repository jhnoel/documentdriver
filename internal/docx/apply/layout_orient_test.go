package apply

import (
	"strings"
	"testing"
)

// TestSetLayoutWritesWhatWasAsked: section.set_layout writes w:orient
// only where the plan gives an orientation; a page size alone neither
// makes one nor changes the stored one, and the size the section has
// writes nothing (ruling B65; contract section 3: "Values take the form
// read shows them in", section 9: untargeted content is unchanged).
func TestSetLayoutWritesWhatWasAsked(t *testing.T) {
	body := func(pgSz string) string {
		return `<w:p w14:paraId="0000000A"><w:pPr><w:sectPr>` + pgSz + `</w:sectPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
	}
	op := func(fields string) string {
		return `{"op":"section.set_layout","at":"section:0000000A",` + fields + `}`
	}
	letter, a4 := `<w:pgSz w:w="12240" w:h="15840"/>`, `<w:pgSz w:w="11906" w:h="16838"/>`
	wide := `<w:pgSz w:w="15840" w:h="12240" w:orient="landscape"/>`
	checkStored(t, []storedCase{
		{name: "size alone, no orientation stored", body: body(letter), op: op(`"page_size":"a4"`), has: a4},
		{name: "width and height alone", body: body(letter), op: op(`"width":400,"height":600`), has: `<w:pgSz w:w="8000" w:h="12000"/>`},
		{name: "width over height", body: body(letter), op: op(`"width":792,"height":612`), has: `<w:pgSz w:w="15840" w:h="12240"/>`},
		{name: "width under height, landscape stored", body: body(wide), op: op(`"width":400,"height":600`), has: `<w:pgSz w:w="8000" w:h="12000" w:orient="landscape"/>`},
		{name: "width, height and orientation", body: body(letter), op: op(`"width":400,"height":600,"orientation":"landscape"`), has: `<w:pgSz w:w="12000" w:h="8000" w:orient="landscape"/>`},
		{name: "size and orientation", body: body(letter), op: op(`"page_size":"a4","orientation":"portrait"`), has: `<w:pgSz w:w="11906" w:h="16838" w:orient="portrait"/>`},
		{name: "orientation", body: body(letter), op: op(`"orientation":"landscape"`), has: wide},
		{name: "size alone keeps a stored orientation", body: body(wide), op: op(`"page_size":"a4"`), has: ` w:orient="landscape"/>`},
		{name: "the size it has", body: body(letter), op: op(`"page_size":"letter"`), noop: true},
		{name: "the size it has, landscape", body: body(wide), op: op(`"page_size":"letter"`), noop: true},
		{name: "the size it has, as width and height", body: body(wide), op: op(`"width":792,"height":612`), noop: true},
	})
	// read shows no orientation where the section stores none.
	path := writeDocx(t, body(letter))
	if _, refused, msg := contractRun(t, path, "direct", op(`"page_size":"a4"`)); refused != "" {
		t.Fatalf("%s: %s", refused, msg)
	}
	if got := mainXML(t, path); strings.Contains(got, "orient") {
		t.Errorf("an orientation nobody asked for: %s", got)
	}
}
