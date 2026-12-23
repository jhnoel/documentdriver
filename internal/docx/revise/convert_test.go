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
