package laws

import (
	"bytes"
	"errors"
	"fmt"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The slide.add laws. A new slide adds parts, which the harness does
// not model, and identity does not apply (an add always adds a slide),
// so they are checked beside it (checkSlideAdd), for the deck's first
// layout and its title layout: read after write (the slide list gains
// the slide at the end, every slide that read still reads, the new slide's objects are
// the placeholders read lists for the layout, in order, ids s2, s3, ...,
// empty, and the layouts read the same), untargeted parts byte for
// byte, the part graph (the slide and its relationships are the only
// new parts; the slide's one relationship is to the layout and it
// reaches nothing the layout did not), no new dangling relationship,
// integrity (well-formed new parts with the slide content type, creation
// ids no input part holds), atomicity under a failing operation and
// save-stage faults, and sequencing with text.set and object.add on the
// new slide.

// addCounts tallies the slide add laws over decks.
type addCounts struct {
	decks, adds, ok, placeholders, atomic, sequenced int
	refused                                          map[string]int
}

// add sums o into c.
func (c *addCounts) add(o addCounts) {
	c.decks += o.decks
	c.adds += o.adds
	c.ok += o.ok
	c.placeholders += o.placeholders
	c.atomic += o.atomic
	c.sequenced += o.sequenced
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	addInts(c.refused, o.refused)
}

// String summarizes the counts.
func (c addCounts) String() string {
	return fmt.Sprintf("decks %d; slide.add %d: %d added (laws checked, %d placeholders), refused %v; atomicity %d plans; sequencing %d pairs",
		c.decks, c.adds, c.ok, c.placeholders, c.refused, c.atomic, c.sequenced)
}

// deckLayouts returns the layouts read lists for the deck, and the
// summary's layouts JSON.
func deckLayouts(path string) ([]model.LayoutInfo, string, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, "", err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, "", err
	}
	lays, om := d.Layouts()
	j, err := view.SlideList(nil, lays, nil, om, "")
	return lays, string(j), err
}

// addTargets returns the layouts the laws add a slide from: the first
// layout read lists and the first of type title, when another.
func addTargets(lays []model.LayoutInfo) []model.LayoutInfo {
	if len(lays) == 0 {
		return nil
	}
	out := lays[:1]
	if i := slices.IndexFunc(lays, func(l model.LayoutInfo) bool { return l.HasType && l.Type == "title" }); i > 0 {
		out = append(out, lays[i])
	}
	return out
}

// noText are the placeholder types a new slide's placeholder has no
// text body for, as PowerPoint writes them (python-pptx's
// ph-unpopulated-placeholders.pptx).
var noText = map[string]bool{"pic": true, "media": true, "tbl": true, "chart": true, "dgm": true, "clipArt": true}

// checkSlideAdd checks the slide.add laws on one deck, adding a slide
// from each of its addTargets layouts, or with all from every layout.
func checkSlideAdd(t *testing.T, src string, all bool, c *addCounts) {
	path := private(t, src)
	_, slides, err := deckSlides(path)
	if err != nil {
		t.Logf("unreadable: %v", err)
		return
	}
	lays, _, err := deckLayouts(path)
	if err != nil {
		t.Logf("layouts unreadable: %v", err)
		return
	}
	c.decks++
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	type added struct {
		layout model.LayoutInfo
		name   string
	}
	var done []added
	targets := addTargets(lays)
	if all {
		targets = lays
	}
	for _, l := range targets {
		c.adds++
		addr := model.ShortName(l.Part)
		dst := filepath.Join(t.TempDir(), "out.pptx")
		err := applyFixed(path, dst, slidePlan(map[string]any{"op": "slide.add", "layout": addr}))
		switch {
		case err != nil && refusedSlideOp(err):
			c.refused[refusalKind(err)]++
			t.Logf("%s: refused: %v", addr, err)
			continue
		case err != nil:
			t.Errorf("%s: %v", addr, err)
			continue
		}
		name, err := addLaws(path, dst, l, slides)
		if err != nil {
			t.Errorf("%s: %v", addr, err)
			continue
		}
		c.ok++
		c.placeholders += len(l.Placeholders)
		done = append(done, added{l, name})
	}
	if len(done) == 0 {
		return
	}
	c.atomic += checkAtomic(t, path, slidePlan(map[string]any{"op": "slide.add", "layout": model.ShortName(done[0].layout.Part)}))
	// Sequencing: [add, b] equals [add] then [b], for b a text.set of
	// the first placeholder that takes text and an object.add on the
	// new slide.
	for _, d := range done {
		a := slidePlan(map[string]any{"op": "slide.add", "layout": model.ShortName(d.layout.Part)})
		bs := []map[string]any{{"op": "object.add", "kind": "shape", "name": "New", "geom": "rect", "box": []float64{10, 10, 50, 50}}}
		if k := slices.IndexFunc(d.layout.Placeholders, func(p derive.PhRef) bool { return !noText[p.Type] }); k >= 0 {
			bs = append(bs, map[string]any{"op": "text.set", "at": fmt.Sprintf("%s/s%d", d.name, k+2), "html": "Added"})
		}
		for _, spec := range bs {
			b := plan(d.name, spec) // object.add without at: onto the new slide
			dir := t.TempDir()
			one, two := filepath.Join(dir, "one.pptx"), filepath.Join(dir, "two.pptx")
			errAB := applyFixed(path, one, a, b)
			errA := applyFixed(path, two, a)
			var errB error
			if errA == nil {
				errB = applyFixed(two, two, b)
			}
			switch {
			case errAB != nil || errA != nil || errB != nil:
				if (errAB == nil) != (errB == nil) || errA != nil {
					t.Errorf("sequencing %s, %s: %v / %v / %v", d.name, spec["op"], errAB, errA, errB)
				}
			default:
				if err := sameReadable(one, two); err != nil {
					t.Errorf("sequencing %s, %s: [add, op] and [add] then [op]: %v", d.name, spec["op"], err)
				}
				c.sequenced++
			}
		}
	}
}

// addLaws checks one slide.add from layout l on src, written to dst
// (the laws in the comment at the top), and returns the new slide's
// address.
func addLaws(src, dst string, l model.LayoutInfo, slides []string) (string, error) {
	_, got, err := deckSlides(dst)
	if err != nil {
		return "", err
	}
	if len(got) != len(slides)+1 || strings.Join(got[:len(slides)], " ") != strings.Join(slides, " ") {
		return "", fmt.Errorf("slides %v from %v", got, slides)
	}
	name := got[len(slides)]
	if slices.Contains(slides, name) {
		return "", fmt.Errorf("the new slide %s has an old address", name)
	}
	var errs []error
	ba, err := unreadSlides(src)
	if err != nil {
		return "", err
	}
	bb, err := unreadSlides(dst)
	if err != nil {
		return "", err
	}
	for s, why := range bb {
		if _, ok := ba[s]; !ok {
			errs = append(errs, fmt.Errorf("%s does not read after the add: %s", s, why))
		}
	}
	_, la, err := deckLayouts(src)
	if err != nil {
		return "", err
	}
	if _, lb, err := deckLayouts(dst); err != nil || lb != la {
		errs = append(errs, fmt.Errorf("the layouts read\n%s\nbefore\n%s (%v)", lb, la, err))
	}
	a, err := opc.Open(src)
	if err != nil {
		return "", err
	}
	defer a.Close()
	b, err := opc.Open(dst)
	if err != nil {
		return "", err
	}
	defer b.Close()
	da, err := model.OpenDeck(a)
	if err != nil {
		return "", err
	}
	db, err := model.OpenDeck(b)
	if err != nil {
		return "", err
	}
	newPart, err := db.ResolveSlide(name)
	if err != nil {
		return "", err
	}
	sl, err := db.ReadSlide(newPart)
	if err != nil {
		return "", err
	}
	if len(sl.Objects) != len(l.Placeholders) {
		errs = append(errs, fmt.Errorf("the new slide has %d objects, the layout lists %d placeholders", len(sl.Objects), len(l.Placeholders)))
	}
	for i, o := range sl.Objects {
		if i >= len(l.Placeholders) {
			break
		}
		ph := l.Placeholders[i]
		j, err := view.ObjectJSON(o, view.Options{Slide: name})
		if err != nil {
			return "", err
		}
		empty := strings.Contains(string(j), `"html":"<p></p>"`)
		hasHTML := strings.Contains(string(j), `"html":`)
		switch {
		case o.ID != fmt.Sprintf("s%d", i+2) || o.Ph == nil || o.Ph.Type != ph.Type || o.Ph.Idx != ph.Idx:
			errs = append(errs, fmt.Errorf("object %d is %s, want placeholder %+v as s%d", i, j, ph, i+2))
		case noText[ph.Type] == hasHTML || hasHTML && !empty:
			errs = append(errs, fmt.Errorf("object %s text: %s", o.ID, j))
		}
	}
	pa, badA, err := readableParts(src)
	if err != nil {
		return "", err
	}
	pb, badB, err := readableParts(dst)
	if err != nil {
		return "", err
	}
	may := map[string]bool{opc.PartKey(da.PresPart): true, opc.PartKey(opc.RelsName(da.PresPart)): true, opc.PartKey(opc.ContentTypesName): true}
	for n, x := range pa {
		y, ok := pb[n]
		switch {
		case !ok:
			errs = append(errs, fmt.Errorf("part %s is gone", n))
		case !bytes.Equal(x, y) && !may[opc.PartKey(n)]:
			errs = append(errs, fmt.Errorf("untargeted part %s changed", n))
		}
	}
	if len(badA) != len(badB) {
		errs = append(errs, fmt.Errorf("unreadable parts %v, before %v", badB, badA))
	}
	ra, err := relsOf(src)
	if err != nil {
		return "", err
	}
	rb, err := relsOf(dst)
	if err != nil {
		return "", err
	}
	presKey := opc.PartKey(da.PresPart)
	for id, tp := range ra[presKey] {
		if rb[presKey][id] != tp {
			errs = append(errs, fmt.Errorf("the presentation's relationship %s to %s changed", id, tp))
		}
	}
	if len(rb[presKey]) != len(ra[presKey])+1 {
		errs = append(errs, fmt.Errorf("the presentation has %d relationships, %d before", len(rb[presKey]), len(ra[presKey])))
	}
	ka := keySet(pa)
	for k := range badA {
		ka[k] = true
	}
	var newKeys []string
	for n := range pb {
		if !ka[opc.PartKey(n)] {
			newKeys = append(newKeys, opc.PartKey(n))
		}
	}
	slices.Sort(newKeys)
	newKey := opc.PartKey(newPart)
	if strings.Join(newKeys, " ") != opc.PartKey(opc.RelsName(newPart))+" "+newKey {
		errs = append(errs, fmt.Errorf("new parts %v", newKeys))
	}
	if targets := rb[newKey]; len(targets) != 1 || targets["rId1"] != opc.PartKey(l.Part) {
		errs = append(errs, fmt.Errorf("the new slide's relationships %v, want rId1 to %s", targets, l.Part))
	}
	fromNew, _ := b.Reach(newPart, nil, nil)
	fromLayout, _ := a.Reach(l.Part, nil, nil)
	for k, n := range fromNew {
		if _, ok := fromLayout[k]; !ok && k != newKey {
			errs = append(errs, fmt.Errorf("the new slide reaches %s, which the layout does not", n))
		}
	}
	ct, err := b.ContentTypes()
	if err != nil {
		return "", err
	}
	if got, _ := ct.Lookup(newPart); got != ctypes.CTApplicationVndOpenxmlformatsOfficedocumentPresentationmlSlideXml {
		errs = append(errs, fmt.Errorf("the new slide's content type is %q", got))
	}
	data := byKey(pb, newPart)
	doc, err := tree.Parse(data)
	if err != nil {
		errs = append(errs, fmt.Errorf("the new slide: %w", err))
	} else {
		doc.Root().Walk(func(n *tree.Node) bool {
			if n.Local() != "creationId" {
				return true
			}
			for _, k := range []string{"id", "val"} {
				if v, ok := n.Attr(k); ok && containsAny(pa, v) {
					errs = append(errs, fmt.Errorf("creation id %s is in the input", v))
				}
			}
			return true
		})
	}
	kb := keySet(pb)
	for k := range badB {
		kb[k] = true
	}
	for srcKey, m := range rb {
		for id, tp := range m {
			if !kb[tp] && ra[srcKey][id] != tp {
				errs = append(errs, fmt.Errorf("%s relationship %s targets %s, which is missing", srcKey, id, tp))
			}
		}
	}
	return name, errors.Join(errs...)
}

// unreadSlides returns the slides of the deck at path that the read
// model cannot read, with the reason: a slide the input could not read
// (a damaged member) is copied through, not repaired.
func unreadSlides(path string) (map[string]string, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, err
	}
	out := map[string]string{}
	for _, s := range d.Slides {
		if _, err := d.ReadSlide(s); err != nil {
			out[s] = err.Error()
		}
	}
	return out, nil
}

// containsAny reports whether any part's bytes contain v.
func containsAny(parts map[string][]byte, v string) bool {
	for _, b := range parts {
		if bytes.Contains(b, []byte(v)) {
			return true
		}
	}
	return false
}

func TestSlideAddLawsFixtures(t *testing.T) {
	c := &addCounts{}
	all := slideFixtures(t)
	all["slides-layouts"] = testdeck.SlidesLayouts(t)
	for name, path := range all {
		t.Run(name, func(t *testing.T) { checkSlideAdd(t, path, true, c) })
	}
	t.Log(c)
	if c.ok == 0 || c.atomic == 0 || c.sequenced == 0 || c.placeholders == 0 {
		t.Fatalf("slide add laws exercised nothing: %v", c)
	}
}

func TestSlideAddLawsCorpus(t *testing.T) {
	t.Parallel() // beside the other corpus suites (corpus_test.go)
	files, missing := nativeFiles(t)
	c := &addCounts{}
	for _, r := range corpustest.Run(t, files, func(t *testing.T, f corpustest.File, d *addCounts) {
		checkSlideAdd(t, f.Path, false, d)
	}) {
		c.add(r.Value)
	}
	t.Logf("%v; %d manifest decks missing on disk", c, missing)
}
