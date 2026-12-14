package laws

import (
	"bytes"
	"errors"
	"fmt"
	"maps"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
)

// The slide.duplicate laws. A copy adds parts, which the harness does
// not model, and identity does not apply (a copy always adds a slide),
// so they are checked beside it (checkSlideDuplicate): read after write
// (the slide list gains the copy right after the source, every slide
// reads, and the copy's objects read exactly as the source's), untargeted
// parts byte for byte, the part graph (every new part is reached from
// the copy and from the package, only through the copy, and the copy
// reaches nothing but its new parts and what the source reached), no new
// dangling relationship, well-formed new parts with a content type, new
// creation ids, atomicity under a failing operation and save-stage
// faults, and sequencing with an object operation on the copy.

// dupCounts tallies the slide duplicate laws over decks.
type dupCounts struct {
	decks, dups, ok, newParts, atomic, sequenced int
	refused                                      map[string]int
}

// add sums o into c.
func (c *dupCounts) add(o dupCounts) {
	c.decks += o.decks
	c.dups += o.dups
	c.ok += o.ok
	c.newParts += o.newParts
	c.atomic += o.atomic
	c.sequenced += o.sequenced
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	addInts(c.refused, o.refused)
}

// String summarizes the counts.
func (c dupCounts) String() string {
	return fmt.Sprintf("decks %d; slide.duplicate %d: %d copied (laws checked, %d new parts), refused %v; atomicity %d plans; sequencing %d pairs",
		c.decks, c.dups, c.ok, c.newParts, c.refused, c.atomic, c.sequenced)
}

// fixedIDs is the id source the duplicate laws apply with, so that two
// runs of the same plan write the same creation ids.
func fixedIDs() ids.Source { return ids.Fixed(7, time.Date(2000, 1, 1, 0, 0, 0, 0, time.UTC)) }

// applyFixed applies the operations to src, writing dst (src itself
// when dst is src), with fixedIDs.
func applyFixed(src, dst string, list ...[]ops.Op) error {
	tx, err := ops.Begin(src, ops.WithIDs(fixedIDs()))
	if err != nil {
		return err
	}
	defer tx.Rollback()
	for _, l := range list {
		for _, op := range l {
			if err := tx.Run(op); err != nil {
				return err
			}
		}
	}
	if dst == src {
		return tx.Commit()
	}
	return tx.CommitTo(dst)
}

// checkSlideDuplicate checks the slide.duplicate laws on one deck,
// copying its first and its last slide (one plan each).
func checkSlideDuplicate(t *testing.T, src string, c *dupCounts) {
	path := private(t, src)
	_, slides, err := deckSlides(path)
	if err != nil || len(slides) == 0 {
		t.Logf("unreadable or no slides: %v", err)
		return
	}
	c.decks++
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	targets := []string{slides[0]}
	if len(slides) > 1 {
		targets = append(targets, slides[len(slides)-1])
	}
	type copied struct{ src, name string }
	var done []copied
	for _, s := range targets {
		c.dups++
		dst := filepath.Join(t.TempDir(), "out.pptx")
		err := applyFixed(path, dst, slidePlan(map[string]any{"op": "slide.duplicate", "at": s}))
		switch {
		case err != nil && refusedSlideOp(err):
			c.refused[refusalKind(err)]++
			t.Logf("%s: refused: %v", s, err)
			continue
		case err != nil:
			t.Errorf("%s: %v", s, err)
			continue
		}
		name, added, err := duplicateLaws(path, dst, s, slides)
		if err != nil {
			t.Errorf("%s: %v", s, err)
			continue
		}
		c.ok++
		c.newParts += added
		done = append(done, copied{s, name})
	}
	if len(done) == 0 {
		return
	}
	c.atomic += checkAtomic(t, path, slidePlan(map[string]any{"op": "slide.duplicate", "at": done[0].src}))
	// Sequencing: [duplicate, object.set on the copy] equals the two
	// plans one after the other.
	for _, d := range done {
		obj, err := writableObject(path, d.src)
		if err != nil || obj == "" {
			continue
		}
		a := slidePlan(map[string]any{"op": "slide.duplicate", "at": d.src})
		b := slidePlan(map[string]any{"op": "object.set", "at": d.name + "/" + obj, "name": "Copied"})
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
				t.Errorf("sequencing %s: %v / %v / %v", d.src, errAB, errA, errB)
			}
		default:
			if err := sameReadable(one, two); err != nil {
				t.Errorf("sequencing %s: [duplicate, set] and [duplicate] then [set]: %v", d.src, err)
			}
			c.sequenced++
		}
	}
}

// writableObject returns the first object of the slide that object.set
// may rename (a shape, connector, picture or group), or "".
func writableObject(path, slide string) (string, error) {
	p, err := opc.Open(path)
	if err != nil {
		return "", err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return "", err
	}
	part, err := d.ResolveSlide(slide)
	if err != nil {
		return "", err
	}
	sl, err := d.ReadSlide(part)
	if err != nil {
		return "", err
	}
	for _, o := range sl.Objects {
		if o.Kind != model.Other {
			return o.ID, nil
		}
	}
	return "", nil
}

// creationIDs finds the value of a creation id in a view's raw XML, which
// a copy has new.
var creationIDs = regexp.MustCompile(`(creationId [^>]*?(?:id|val)=\\")[^"\\]*`)

// slideViews returns the JSON view of every object of a slide, with the
// slide's address in ids replaced by "slide" and creation ids blanked,
// so that a copy's objects compare equal to its source's.
func slideViews(d *model.Deck, part string) ([]string, error) {
	sl, err := d.ReadSlide(part)
	if err != nil {
		return nil, err
	}
	var out []string
	for _, o := range sl.Objects {
		j, err := view.ObjectJSON(o, view.Options{Slide: sl.Name, Detail: view.Full})
		if err != nil {
			return nil, err
		}
		v := strings.ReplaceAll(string(j), `"`+sl.Name+`/`, `"slide/`)
		out = append(out, creationIDs.ReplaceAllString(v, "${1}*"))
	}
	return out, nil
}

// duplicateLaws checks one copy of slide s of src, written to dst, and
// returns the copy's address and the number of parts it added:
//
//   - read after write: dst's slide list is src's with one new slide
//     right after s, whose address no part of src has; every slide
//     reads, and the copy's objects read as s's do (full detail);
//   - untargeted: every part of src is in dst byte for byte, except the
//     presentation part, its relationships (which only gain one), the
//     content types and the comment authors;
//   - part graph: every new part is reached from the copy and from the
//     package root, and not from the root without passing through the
//     copy; everything the copy reaches is new or was reached by s;
//   - no new dangling relationship: a relationship of dst to a part dst
//     lacks targets what one of src already did;
//   - integrity: every new XML part is well formed, every new part has a
//     content type, and no a16:creationId of the copy is one of s's.
func duplicateLaws(src, dst, s string, slides []string) (string, int, error) {
	_, got, err := deckSlides(dst)
	if err != nil {
		return "", 0, err
	}
	i := slices.Index(slides, s)
	if len(got) != len(slides)+1 || i < 0 {
		return "", 0, fmt.Errorf("slides %v from %v", got, slides)
	}
	name := got[i+1]
	want := slices.Insert(slices.Clone(slides), i+1, name)
	if strings.Join(got, " ") != strings.Join(want, " ") || slices.Contains(slides, name) {
		return "", 0, fmt.Errorf("slides %v, want %v with a new slide after %s", got, slides, s)
	}
	if err := readAll(dst); err != nil {
		return "", 0, err
	}
	pa, badA, err := readableParts(src)
	if err != nil {
		return "", 0, err
	}
	pb, badB, err := readableParts(dst)
	if err != nil {
		return "", 0, err
	}
	var errs []error
	for k := range badB {
		if !badA[k] {
			errs = append(errs, fmt.Errorf("part %s does not read in the output", k))
		}
	}
	ra, err := relsOf(src)
	if err != nil {
		return "", 0, err
	}
	rb, err := relsOf(dst)
	if err != nil {
		return "", 0, err
	}
	a, err := opc.Open(src)
	if err != nil {
		return "", 0, err
	}
	defer a.Close()
	b, err := opc.Open(dst)
	if err != nil {
		return "", 0, err
	}
	defer b.Close()
	da, err := model.OpenDeck(a)
	if err != nil {
		return "", 0, err
	}
	db, err := model.OpenDeck(b)
	if err != nil {
		return "", 0, err
	}
	srcPart, err := da.ResolveSlide(s)
	if err != nil {
		return "", 0, err
	}
	newPart, err := db.ResolveSlide(name)
	if err != nil {
		return "", 0, err
	}
	va, err := slideViews(da, srcPart)
	if err != nil {
		return "", 0, err
	}
	vb, err := slideViews(db, newPart)
	if err != nil {
		return "", 0, err
	}
	if strings.Join(va, "\n") != strings.Join(vb, "\n") {
		errs = append(errs, fmt.Errorf("the copy reads\n%s\nthe source\n%s", strings.Join(vb, "\n"), strings.Join(va, "\n")))
	}
	may := map[string]bool{opc.PartKey(da.PresPart): true, opc.PartKey(opc.RelsName(da.PresPart)): true, opc.PartKey(opc.ContentTypesName): true}
	if prels, err := a.Rels(da.PresPart); err == nil {
		for _, r := range prels.ByType(ctypes.RelCommentAuthors) {
			if tp, err := prels.TargetPart(r); err == nil {
				may[opc.PartKey(tp)] = true
			}
		}
	}
	for n, x := range pa {
		y, ok := pb[n]
		switch {
		case !ok:
			errs = append(errs, fmt.Errorf("part %s is gone", n))
		case bytes.Equal(x, y) || may[opc.PartKey(n)]:
		default:
			errs = append(errs, fmt.Errorf("untargeted part %s changed", n))
		}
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
	added := map[string]string{}
	for n := range pb {
		if !ka[opc.PartKey(n)] {
			added[opc.PartKey(n)] = n
		}
	}
	newKey := opc.PartKey(newPart)
	fromCopy, _ := b.Reach(newPart, nil, nil)
	fromRoot, _ := b.Reach("/", nil, nil)
	without, _ := b.Reach("/", func(n string) bool { return opc.PartKey(n) == newKey }, nil)
	fromSource, _ := a.Reach(srcPart, nil, nil)
	ct, err := b.ContentTypes()
	if err != nil {
		return "", 0, err
	}
	for k, n := range added {
		if strings.HasSuffix(k, ".rels") {
			continue // a relationships part: not a target
		}
		if _, ok := fromCopy[k]; !ok {
			errs = append(errs, fmt.Errorf("new part %s is not reached from the copy", n))
		}
		if _, ok := fromRoot[k]; !ok {
			errs = append(errs, fmt.Errorf("new part %s is not reached from the package", n))
		}
		if _, ok := without[k]; ok {
			errs = append(errs, fmt.Errorf("new part %s is reached without the copy", n))
		}
		if _, ok := ct.Lookup(n); !ok {
			errs = append(errs, fmt.Errorf("new part %s has no content type", n))
		}
		if b.IsXML(n) {
			if _, err := tree.Parse(byKey(pb, n)); err != nil {
				errs = append(errs, fmt.Errorf("new part %s: %w", n, err))
			}
		}
	}
	for k, n := range fromCopy {
		_, isNew := added[k]
		_, shared := fromSource[k]
		if !isNew && !shared {
			errs = append(errs, fmt.Errorf("the copy reaches %s, which the source did not", n))
		}
	}
	dangled := map[string]bool{}
	for _, m := range ra {
		for _, tp := range m {
			if !ka[tp] {
				dangled[tp] = true
			}
		}
	}
	kb := keySet(pb)
	for k := range badB {
		kb[k] = true
	}
	for srcKey, m := range rb {
		for id, tp := range m {
			if !kb[tp] && !dangled[tp] {
				errs = append(errs, fmt.Errorf("%s relationship %s targets %s, which is missing", srcKey, id, tp))
			}
		}
	}
	cids := func(data []byte) map[string]bool {
		out := map[string]bool{}
		doc, err := tree.Parse(data)
		if err != nil {
			return out
		}
		doc.Root().Walk(func(n *tree.Node) bool {
			if n.Local() == "creationId" {
				if v, ok := n.Attr("id"); ok {
					out[v] = true
				}
			}
			return true
		})
		return out
	}
	old := cids(byKey(pa, srcPart))
	for v := range cids(byKey(pb, newPart)) {
		if old[v] {
			errs = append(errs, fmt.Errorf("the copy keeps a16:creationId %s", v))
		}
	}
	return name, len(added), errors.Join(errs...)
}

// readableParts returns every part of the package at path that reads,
// uncompressed, by name, and the keys of those that do not (a member
// whose stored checksum is wrong, in a damaged input): an operation
// copies those through as they are, so the laws compare the rest.
func readableParts(path string) (map[string][]byte, map[string]bool, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, nil, err
	}
	defer p.Close()
	out, bad := map[string][]byte{}, map[string]bool{}
	for _, n := range p.Names() {
		pt, err := p.Part(n)
		if err != nil {
			return nil, nil, err
		}
		b, err := pt.Bytes()
		if err != nil {
			bad[opc.PartKey(n)] = true
			continue
		}
		out[n] = b
	}
	return out, bad, nil
}

// sameReadable fails unless the packages at a and b have the same
// parts, the same ones unreadable, and the readable ones byte for byte
// (harness.SameParts, for decks with a damaged member).
func sameReadable(a, b string) error {
	pa, badA, err := readableParts(a)
	if err != nil {
		return err
	}
	pb, badB, err := readableParts(b)
	if err != nil {
		return err
	}
	if !maps.Equal(badA, badB) || len(pa) != len(pb) {
		return fmt.Errorf("parts differ: %d and %d readable, unreadable %v and %v", len(pa), len(pb), badA, badB)
	}
	for n, x := range pa {
		if y, ok := pb[n]; !ok || !bytes.Equal(x, y) {
			return fmt.Errorf("part %s differs", n)
		}
	}
	return nil
}

// byKey returns the bytes of part name in parts, matched by PartKey.
func byKey(parts map[string][]byte, name string) []byte {
	for n, b := range parts {
		if opc.PartKey(n) == opc.PartKey(name) {
			return b
		}
	}
	return nil
}

func TestSlideDuplicateLawsFixtures(t *testing.T) {
	c := &dupCounts{}
	for name, path := range slideFixtures(t) {
		t.Run(name, func(t *testing.T) { checkSlideDuplicate(t, path, c) })
	}
	t.Log(c)
	if c.ok == 0 || c.atomic == 0 || c.sequenced == 0 || c.newParts == 0 {
		t.Fatalf("slide duplicate laws exercised nothing: %v", c)
	}
}

func TestSlideDuplicateLawsCorpus(t *testing.T) {
	t.Parallel() // beside the other corpus suites (corpus_test.go)
	files, missing := nativeFiles(t)
	c := &dupCounts{}
	for _, r := range corpustest.Run(t, files, func(t *testing.T, f corpustest.File, d *dupCounts) {
		checkSlideDuplicate(t, f.Path, d)
	}) {
		c.add(r.Value)
	}
	t.Logf("%v; %d manifest decks missing on disk", c, missing)
}
