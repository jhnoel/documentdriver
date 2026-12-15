package model

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestAssets: a package's image parts become assets in URL order,
// numbered from 1 for their aliases with their own extension; parts of
// the same bytes and extension share one asset (sorted parts, the last
// one's media type and size), the same bytes under another extension
// are an asset of their own, and a part ImageMIME does not name is no
// asset. Payloads carry the bytes; without them there are none.
func TestAssets(t *testing.T) {
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "word/media/b.png", Body: "same"},
		opc.ZipMember{Name: "word/media/a.png", Body: "same"},
		opc.ZipMember{Name: "word/media/c.JPG", Body: "same"},
		opc.ZipMember{Name: "word/media/d.png", Body: "other"},
		opc.ZipMember{Name: "word/media/e.emf", Body: "not listed"},
	)
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := Open(b)
	if err != nil {
		t.Fatal(err)
	}
	got := Assets(pkg, true)
	want := map[string][]string{
		AssetURL("a.png", []byte("same")):  {"word/media/a.png", "word/media/b.png"},
		AssetURL("c.jpg", []byte("same")):  {"word/media/c.JPG"},
		AssetURL("d.png", []byte("other")): {"word/media/d.png"},
	}
	if len(got) != len(want) {
		t.Fatalf("got %d assets, want %d: %+v", len(got), len(want), got)
	}
	aliases := AssetAliases(pkg)
	for i, a := range got {
		if i > 0 && got[i-1].URL >= a.URL {
			t.Errorf("assets not in URL order: %s before %s", got[i-1].URL, a.URL)
		}
		alias := "assets/i" + string(rune('1'+i)) + "." + ImageExt(a.URL)
		if a.Alias != alias || aliases[a.URL] != alias {
			t.Errorf("asset %d (%s): alias %s, AssetAliases %s; want %s", i, a.URL, a.Alias, aliases[a.URL], alias)
		}
		if !slices.Equal(a.Parts, want[a.URL]) {
			t.Errorf("asset %s: parts %v, want %v", a.URL, a.Parts, want[a.URL])
		}
		if a.Size != len(a.Data) || a.Size == 0 {
			t.Errorf("asset %s: size %d, data %q", a.URL, a.Size, a.Data)
		}
	}
	for _, a := range Assets(pkg, false) {
		if a.Data != nil {
			t.Errorf("asset %s carries bytes without payloads", a.URL)
		}
	}
}
