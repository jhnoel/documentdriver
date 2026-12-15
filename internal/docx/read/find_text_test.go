package read

import (
	"testing"
)

// twoObjects is a paragraph of two runs, one holding a w:drawing inside
// an mc:AlternateContent with a Choice and no Fallback, the other a
// w:pict (tdf159158 in small), then a paragraph holding only the first,
// then one whose run holds an element of another vocabulary, which read
// shows as one opaque object.
const twoObjects = `<w:p w14:paraId="00000001" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">` +
	`<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing/></mc:Choice></mc:AlternateContent></w:r>` +
	`<w:r><w:pict/></w:r></w:p>` +
	`<w:p w14:paraId="00000002" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">` +
	`<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing/></mc:Choice></mc:AlternateContent></w:r></w:p>` +
	`<w:p w14:paraId="00000003"><w:r><w:t>a</w:t><x:z xmlns:x="urn:x"><w:t>b</w:t></x:z></w:r></w:p>`

// findHits runs find on in and returns its hits by id.
func findHits(t *testing.T, in []byte, query, v string) map[string]Object {
	t.Helper()
	f, err := Find(in, query, false, v, Options{})
	if err != nil {
		t.Fatalf("find %q --view %s: %v", query, v, err)
	}
	out := map[string]Object{}
	for _, m := range f.Value["matches"].([]any) {
		o := m.(Object)
		out[o["id"].(string)] = o
	}
	return out
}

// TestFindTextCountsWhatReadShows is ruling B76 (c) and (d) for find:
// find's text counts every object read shows as an element, so an
// mc:AlternateContent in a run is one U+FFFC beside the w:pict of the next
// run, as read shows two opaque drawings, and an unknown element in a run
// is one U+FFFC, as read shows it; and content outside a run,
// which read does not show, is not counted, so find for it matches
// nothing. Where that text differs from the paragraph's own current text
// (the text select matches), selectable_text gives the latter (B77), an
// empty one included.
func TestFindTextCountsWhatReadShows(t *testing.T) {
	in := docOnly(t, twoObjects)
	for _, v := range []string{"markup", "final", "original"} {
		r, err := Read(in, "document", v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		shown, err := markupTexts(r.Value["markup"].(string))
		if err != nil {
			t.Fatal(err)
		}
		hits := findHits(t, in, "", v)
		for id, want := range map[string]string{"00000001": "\uFFFC\uFFFC", "00000002": "\uFFFC", "00000003": "a\uFFFC"} {
			if shown[id] != want || hits[id]["text"] != want {
				t.Errorf("--view %s %s: read shows %q, find's text %q, want %q", v, id, shown[id], hits[id]["text"], want)
			}
		}
		for id, own := range map[string]string{"00000001": "\uFFFC", "00000002": "", "00000003": "ab"} {
			if sel, ok := hits[id]["selectable_text"]; !ok || sel != own {
				t.Errorf("--view %s %s: selectable_text %q (present %v), want %q", v, id, sel, ok, own)
			}
		}
	}

	in = docOnly(t, outsideRun)
	for _, v := range []string{"markup", "final", "original"} {
		hits := findHits(t, in, "", v)
		for id, want := range map[string]string{"00000001": "kept", "00000002": "linked", "00000003": "clean"} {
			if hits[id]["text"] != want {
				t.Errorf("--view %s %s: find's text %q, want %q", v, id, hits[id]["text"], want)
			}
		}
		if sel := hits["00000001"]["selectable_text"]; sel != "\nkeptbare" {
			t.Errorf("--view %s: selectable_text %q, want the paragraph's own text %q", v, sel, "\nkeptbare")
		}
		for _, q := range []string{"bare", "loose", "keptbare"} {
			if hits := findHits(t, in, q, v); len(hits) != 0 {
				t.Errorf("find %q --view %s: %v, want no match (the text is outside a run)", q, v, hits)
			}
		}
	}
}
