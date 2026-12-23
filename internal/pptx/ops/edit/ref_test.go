package edit

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

const slide1 = "/ppt/slides/slide1.xml"

func workspace(t *testing.T, path string) *Workspace {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { p.Close() })
	return New(p)
}

func TestResolve(t *testing.T) {
	w := workspace(t, testdeck.Diagram(t))
	cases := []struct {
		addr, want string
		err        error
	}{
		{"slide1#10", "slide1#10", nil},
		{"slide1#s10", "slide1#10", nil},
		{"slide1#40~2", "slide1#40~2", nil},
		{"slide1.xml#21", "slide1#21", nil},
		{"/ppt/slides/slide1.xml#30", "slide1#30", nil},
		{"slide1#40~3", "", ErrNoObject},
		{"slide1#999", "", ErrNoObject},
		{"slide2#10", "", ErrBadAddress},
		{"slide1#10~0", "", ErrBadAddress},
		{"slide1", "", ErrBadAddress},
		{"slide1#slide1/s10", "", ErrBadAddress},
		{"slide1#s10~", "", ErrBadAddress},
	}
	for _, c := range cases {
		r, err := w.Resolve(c.addr)
		if c.err != nil {
			if !errors.Is(err, c.err) {
				t.Errorf("%s: err = %v, want %v", c.addr, err, c.err)
			}
			continue
		}
		if err != nil || r.Key() != c.want || r.Part() != slide1 {
			t.Errorf("%s: %v, %v", c.addr, r, err)
		}
	}
	if r, _ := w.Resolve("slide1#40~2"); r.Short() != "s40~2" || r.ID() != "40" || r.Ord() != 2 {
		t.Errorf("Short = %s", r.Short())
	}
}

// TestValidObjectID: the plan grammar of an object id on a slide is s,
// the id as read shows it, and ~n (n from 1) for the nth sharing it.
func TestValidObjectID(t *testing.T) {
	for s, want := range map[string]bool{
		"s17": true, "s17~2": true, "s-1": true, "szz": true,
		"": false, "s": false, "17": false, "zz": false, "s17~": false, "s17~0": false,
		"s17~x": false, "s17~2~3": false, "s1/s2": false, "s1#2": false, "s1:3": false, "$a": false,
	} {
		if got := ValidObjectID(s); got != want {
			t.Errorf("ValidObjectID(%q) = %v, want %v", s, got, want)
		}
	}
}

func TestAliases(t *testing.T) {
	w := workspace(t, testdeck.Diagram(t))
	if _, err := w.ResolveIn(slide1, "$cache"); !errors.Is(err, ErrNoObject) {
		t.Fatalf("unbound alias: %v", err)
	}
	r, _ := w.Resolve("slide1#11")
	a, ok := ParseAlias("$cache")
	if !ok {
		t.Fatal("ParseAlias")
	}
	if err := w.Bind(a, r); err != nil {
		t.Fatal(err)
	}
	if err := w.Bind(a, r); err == nil {
		t.Fatal("alias bound twice")
	}
	if got, err := w.ResolveIn(slide1, "$cache"); err != nil || got != r {
		t.Fatalf("ResolveIn($cache) = %v, %v", got, err)
	}
	for _, bad := range []string{"cache", "$", "$a b"} {
		if _, ok := ParseAlias(bad); ok {
			t.Errorf("ParseAlias(%q) accepted", bad)
		}
	}
}

func TestResolveGlueIsExplicit(t *testing.T) {
	w := workspace(t, testdeck.Diagram(t))
	if r, err := w.ResolveGlue(slide1, "10"); err != nil || r.Short() != "s10" {
		t.Fatalf("ResolveGlue(10) = %v, %v", r, err)
	}
	if _, err := w.ResolveGlue(slide1, "40"); !errors.Is(err, ErrAmbiguous) || err.Error() != "ambiguous glue id: id 40 is shared by s40, s40~2" {
		t.Fatalf("ResolveGlue(40) err = %v", err)
	}
	if _, err := w.ResolveGlue(slide1, "999"); !errors.Is(err, ErrNoObject) {
		t.Fatalf("ResolveGlue(999) err = %v", err)
	}
}

func TestNextIDScansEveryBranch(t *testing.T) {
	w := workspace(t, testdeck.Diagram(t))
	// The largest cNvPr id is 71, but a dangling connector is glued to id
	// 999: a new object must not take it. Ids in groups and in both
	// branches of mc:AlternateContent count too.
	for _, want := range []string{"1000", "1001"} {
		got, err := w.NextID(slide1)
		if err != nil || got != want {
			t.Fatalf("NextID = %s, %v; want %s", got, err, want)
		}
	}
}

// TestNextIDExhausted: a slide holding the largest object id, or a number
// above it, has no free one; no id is made up for a new object.
func TestNextIDExhausted(t *testing.T) {
	for _, id := range []string{"4294967295", "4294967296", "9223372036854775807"} {
		w := workspace(t, testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": []byte(
			`<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="` + id + `" name=""/></p:nvGrpSpPr></p:spTree></p:cSld></p:sld>`)}))
		if got, err := w.NextID(slide1); err == nil {
			t.Errorf("largest id %s: NextID = %s, want an error", id, got)
		}
	}
}

// TestNextIDPassesAnimationTargets: an id only the timing tree still
// names (spid) is not given to a new object; the spid of a control and of
// an embedded object names a VML shape and does not count.
func TestNextIDPassesAnimationTargets(t *testing.T) {
	const (
		legacy = `<p:oleObj spid="77"/><p:control spid="1026"/>`
		timing = `<p:timing><p:tnLst><p:spTgt spid="9"/></p:tnLst><p:bldLst><p:bldP spid=" 12 " grpId="0"/></p:bldLst></p:timing>`
	)
	for _, c := range []struct{ markup, want string }{{legacy, "4"}, {legacy + timing, "13"}} {
		slide := `<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:cNvPr id="3"/></p:spTree></p:cSld>` + c.markup + `</p:sld>`
		w := workspace(t, testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": []byte(slide)}))
		if got, err := w.NextID(slide1); err != nil || got != c.want {
			t.Errorf("%s: NextID = %s, %v; want %s", c.markup, got, err, c.want)
		}
	}
}

// TestNextIDBelowAnAnimationTarget: an animation target that holds the
// largest object id does not use up the ids; the new ones are the lowest no
// object, connector or animation names. A larger spid does not count.
func TestNextIDBelowAnAnimationTarget(t *testing.T) {
	for _, c := range []struct {
		spid string
		want []string
	}{
		{"4294967295", []string{"2", "4", "7"}},
		{"4294967296", []string{"7", "8", "9"}},
		{"9223372036854775807", []string{"7", "8", "9"}},
	} {
		slide := `<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:cNvPr id="1"/><p:cNvPr id="3"/><p:stCxn id="5"/></p:spTree></p:cSld><p:timing><p:spTgt spid="6"/><p:spTgt spid="` + c.spid + `"/></p:timing></p:sld>`
		w := workspace(t, testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": []byte(slide)}))
		for _, want := range c.want {
			if got, err := w.NextID(slide1); err != nil || got != want {
				t.Errorf("spid %s: NextID = %s, %v; want %s", c.spid, got, err, want)
			}
		}
	}
}
