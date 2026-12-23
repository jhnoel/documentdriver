package revise

import (
	"slices"
	"testing"
)

// TestConvertNestedDeletion: a deletion inside another one, both in a
// converted insertion, goes with the outer one and counts as converted.
func TestConvertNestedDeletion(t *testing.T) {
	x := parse(t, `<w:p><w:ins w:id="1"><w:r><w:t>i</w:t></w:r><w:del w:id="2"><w:r><w:delText>a</w:delText></w:r><w:del w:id="3"><w:r><w:delText>b</w:delText></w:r></w:del></w:del></w:ins></w:p>`)
	done, err := Convert(private(x), Scope(x), ConvertOptions{})
	if err != nil {
		t.Fatal(err)
	}
	if done.Inserted != 1 || done.Deleted != 2 || !slices.Equal(done.IDs, []string{"1", "2", "3"}) {
		t.Errorf("done = %+v", done)
	}
	const want = `<w:p><w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>i</w:t></w:r></w:p>`
	if got := bodyOf(x); got != want {
		t.Errorf("got  %s\nwant %s", got, want)
	}
}

// TestConvertGapOfRemovedText: a deletion beside an insertion whose text at
// that side was deleted again takes a space only for the text that stays.
func TestConvertGapOfRemovedText(t *testing.T) {
	const old = `<w:del w:id="1"><w:r><w:delText>old</w:delText></w:r></w:del>`
	const gone = `<w:del w:id="3"><w:r><w:delText>gone</w:delText></w:r></w:del>`
	const struck = `<w:r><w:rPr><w:strike/></w:rPr><w:t>old</w:t></w:r>`
	const space = `<w:r><w:t xml:space="preserve"> </w:t></w:r>`
	const added = `<w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>new</w:t></w:r>`
	for _, tc := range []struct{ name, ins, want string }{
		{"all of it", gone, struck},
		{"its start", gone + `<w:r><w:t>new</w:t></w:r>`, struck + space + added},
	} {
		x := parse(t, `<w:p>`+old+`<w:ins w:id="2">`+tc.ins+`</w:ins></w:p>`)
		if _, err := Convert(private(x), Scope(x), ConvertOptions{}); err != nil {
			t.Fatalf("%s: %v", tc.name, err)
		}
		if got, want := bodyOf(x), `<w:p>`+tc.want+`</w:p>`; got != want {
			t.Errorf("%s:\ngot  %s\nwant %s", tc.name, got, want)
		}
	}
}
