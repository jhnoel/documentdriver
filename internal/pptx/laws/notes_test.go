package laws

import (
	"fmt"
	"maps"
	"math/rand/v2"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	harness "github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The speaker notes laws. A slide's notes, as read lists them, are a
// harness suite: the target is the slide (its notes slide the part
// written), its value the notes HTML, set by slide.set_speaker_notes; the
// notes slide's body placeholder is the one unit it owns. Making a notes
// slide for a slide without one adds parts, which the harness does not
// model, so those laws are checked beside it (checkNotesCreate).

// notesValues are the notes the inverse law varies to: plain, formatted
// and several paragraphs (no links, which would add relationships to a
// part the harness holds untargeted).
var notesValues = []string{"<p>Law notes</p>", "<p>First</p><p><b>Second</b> <i>line</i></p>", "<p>One</p><p></p><p>Three</p>"}

// deckNotes returns the deck's slides in order with their notes.
func deckNotes(path string) ([]model.SlideInfo, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, err
	}
	return d.List()
}

// notesSuite is the speaker notes law suite: every slide whose notes
// read shows.
func notesSuite(budget int) *harness.Suite[string] {
	return &harness.Suite[string]{
		Name: "slide notes",
		Read: func(path string) ([]harness.Value[string], error) {
			list, err := deckNotes(path)
			if err != nil {
				return nil, err
			}
			var out []harness.Value[string]
			for _, s := range list {
				if s.Notes.Shown {
					out = append(out, harness.Value[string]{Target: harness.Target{Part: s.Notes.Part, Addr: s.Name}, V: s.Notes.HTML})
				}
			}
			return out, nil
		},
		Show: func(v string) string { return v },
		Set: func(t harness.Target, v string) harness.Op {
			return slidePlan(map[string]any{"op": "slide.set_speaker_notes", "at": t.Addr, "html": v})
		},
		Vary: func(rng *rand.Rand, _ harness.Target, cur string) string {
			var cands []string
			for _, v := range notesValues {
				if v != cur {
					cands = append(cands, v)
				}
			}
			return cands[rng.IntN(len(cands))]
		},
		Apply:   applyPlan,
		Refused: refusedSlideOp,
		Units:   edit.Units(),
		Owns: func(_ harness.Target, e *tree.Node) bool {
			ph, ok := derive.ReadPh(e)
			return ok && ph.Type == "body" && derive.Is(e, derive.PML, "sp") && derive.Is(e.Parent(), derive.PML, "spTree")
		},
		Fail:   failing,
		Budget: budget,
	}
}

// notesCounts tallies the notes creation laws over decks.
type notesCounts struct {
	decks, tried, created, atomic, sequenced int
	refused                                  map[string]int
}

// add sums o into c.
func (c *notesCounts) add(o notesCounts) {
	c.decks += o.decks
	c.tried += o.tried
	c.created += o.created
	c.atomic += o.atomic
	c.sequenced += o.sequenced
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	addInts(c.refused, o.refused)
}

// String summarizes the counts.
func (c notesCounts) String() string {
	return fmt.Sprintf("decks %d; notes slide made on %d slides without one: %d made (laws checked), refused %v; atomicity %d plans; sequencing %d pairs",
		c.decks, c.tried, c.created, c.refused, c.atomic, c.sequenced)
}

// checkNotesCreate checks the laws of slide.set_speaker_notes on the first slide
// of the deck without a notes slide, which makes one:
//
//   - read after write: the slide reads with the notes set, every other
//     slide's notes as before, and every slide reads;
//   - untargeted: the only parts that change are the content types and
//     the slide's relationships, and the only new ones a notes slide and
//     its relationships;
//   - the new notes slide relates to the slide and the notes master, the
//     slide to it, and no relationship dangles that did not;
//   - "" on that slide writes nothing;
//   - atomicity: a failing operation after it, and save-stage faults,
//     leave the deck as it was;
//   - sequencing: with slide.duplicate and with slide.delete of the
//     slide, [a, b] equals [a] then [b].
func checkNotesCreate(t *testing.T, src string, c *notesCounts) {
	path := private(t, src)
	before, err := deckNotes(path)
	if err != nil || len(before) == 0 {
		t.Logf("unreadable or no slides: %v", err)
		return
	}
	if _, err := harness.Parts(path); err != nil {
		// A member that does not decompress (a fuzz crasher's): the
		// tool copies it through, but its parts cannot be compared.
		t.Logf("parts cannot be compared: %v", err)
		return
	}
	c.decks++
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	i := slices.IndexFunc(before, func(s model.SlideInfo) bool { return s.Notes.Part == "" })
	if i < 0 {
		return
	}
	slide := before[i].Name
	set := slidePlan(map[string]any{"op": "slide.set_speaker_notes", "at": slide, "html": notesValues[0]})
	c.tried++
	if err := applyPlan(path, path, []harness.Op{slidePlan(map[string]any{"op": "slide.set_speaker_notes", "at": slide, "html": ""})}); err != nil {
		t.Errorf("%s: \"\" on a slide without notes: %v", slide, err)
	} else if err := harness.SameParts(src, path, ""); err != nil {
		t.Errorf("%s: \"\" on a slide without notes wrote: %v", slide, err)
	}
	dst := filepath.Join(t.TempDir(), "out.pptx")
	err = applyPlan(path, dst, []harness.Op{set})
	switch {
	case err != nil && refusedSlideOp(err):
		c.refused[refusalKind(err)]++
		t.Logf("%s: refused: %v", slide, err)
		return
	case err != nil:
		t.Errorf("%s: %v", slide, err)
		return
	}
	if err := notesCreateLaws(path, dst, before, i); err != nil {
		t.Errorf("%s: %v", slide, err)
		return
	}
	c.created++
	c.atomic += checkAtomic(t, path, set)
	for _, b := range []map[string]any{{"op": "slide.duplicate", "at": slide}, {"op": "slide.delete", "at": slide}} {
		other := slidePlan(b)
		dir := t.TempDir()
		one, two := filepath.Join(dir, "one.pptx"), filepath.Join(dir, "two.pptx")
		// Fixed ids: slide.duplicate gives the copy new creation ids.
		errAB := applyFixed(path, one, set, other)
		errA := applyFixed(path, two, set)
		var errB error
		if errA == nil {
			errB = applyFixed(two, two, other)
		}
		switch {
		case errAB != nil || errA != nil || errB != nil:
			if !refusedSlideOp(errAB) || !refusedSlideOp(errB) {
				t.Errorf("sequencing with %s: %v / %v / %v", b["op"], errAB, errA, errB)
			}
			continue
		}
		if err := harness.SameParts(one, two, ""); err != nil {
			t.Errorf("sequencing with %s: [a, b] and [a] then [b]: %v", b["op"], err)
			continue
		}
		if err := notesAfter(one, b["op"].(string), slide, showing(before)); err != nil {
			t.Errorf("sequencing with %s: %v", b["op"], err)
			continue
		}
		c.sequenced++
	}
}

// notesAfter checks what a plan of slide.set_speaker_notes of notesValues[0]
// on slide followed by op (slide.duplicate or slide.delete of it) leaves,
// in a deck where base slides showed those notes before: the copy shows
// them too, or the notes slide went with the slide.
func notesAfter(path, op, slide string, base int) error {
	list, err := deckNotes(path)
	if err != nil {
		return err
	}
	want := base + 2
	if op == "slide.delete" {
		want = base
		if slices.ContainsFunc(list, func(s model.SlideInfo) bool { return s.Name == slide }) {
			return fmt.Errorf("%s is still listed", slide)
		}
	}
	if n := showing(list); n != want {
		return fmt.Errorf("after %s, %d slides show the notes set, want %d", op, n, want)
	}
	return nil
}

// showing counts the slides of the list whose notes read notesValues[0].
func showing(list []model.SlideInfo) int {
	n := 0
	for _, s := range list {
		if s.Notes.Shown && s.Notes.HTML == notesValues[0] {
			n++
		}
	}
	return n
}

// notesCreateLaws checks the deck dst that slide.set_speaker_notes of
// notesValues[0] on slide before[i] (which had no notes slide) made from
// src.
func notesCreateLaws(src, dst string, before []model.SlideInfo, i int) error {
	after, err := deckNotes(dst)
	if err != nil {
		return err
	}
	if len(after) != len(before) {
		return fmt.Errorf("%d slides became %d", len(before), len(after))
	}
	for k := range before {
		want := before[k].Notes
		if k == i {
			if !after[k].Notes.Shown || after[k].Notes.HTML != notesValues[0] {
				return fmt.Errorf("the notes read %+v, want %s", after[k].Notes, notesValues[0])
			}
			continue
		}
		if after[k].Notes != want {
			return fmt.Errorf("%s: notes %+v became %+v", before[k].Name, want, after[k].Notes)
		}
	}
	if err := readAll(dst); err != nil {
		return err
	}
	pa, err := harness.Parts(src)
	if err != nil {
		return err
	}
	pb, err := harness.Parts(dst)
	if err != nil {
		return err
	}
	notes := after[i].Notes.Part
	slideRels := opc.RelsName(before[i].Part)
	may := map[string]bool{opc.PartKey(opc.ContentTypesName): true, opc.PartKey(slideRels): true}
	newParts := map[string]bool{opc.PartKey(notes): true, opc.PartKey(opc.RelsName(notes)): true}
	ka := keySet(pa)
	for _, n := range slices.Sorted(maps.Keys(pb)) {
		k := opc.PartKey(n)
		a, ok := pa[n]
		switch {
		case !ok && !newParts[k]:
			return fmt.Errorf("unexpected new part %s", n)
		case !ok:
		case !may[k] && string(a) != string(pb[n]):
			return fmt.Errorf("untargeted part %s changed", n)
		}
	}
	for n := range pa {
		if _, ok := pb[n]; !ok {
			return fmt.Errorf("part %s is gone", n)
		}
	}
	if ka[opc.PartKey(notes)] {
		return fmt.Errorf("the new notes slide %s took the name of a part the deck had", notes)
	}
	rb, err := relsOf(dst)
	if err != nil {
		return err
	}
	ra, err := relsOf(src)
	if err != nil {
		return err
	}
	kb := keySet(pb)
	mine := rb[opc.PartKey(notes)]
	var toSlide, toMaster bool
	for _, tp := range mine {
		toSlide = toSlide || tp == opc.PartKey(before[i].Part)
		toMaster = toMaster || kb[tp] && tp != opc.PartKey(before[i].Part)
	}
	if !toSlide || !toMaster || len(mine) != 2 {
		return fmt.Errorf("the notes slide's relationships %v do not name the slide and a notes master", mine)
	}
	var back int
	for id, tp := range rb[opc.PartKey(before[i].Part)] {
		if tp == opc.PartKey(notes) {
			back++
		} else if ra[opc.PartKey(before[i].Part)][id] != tp {
			return fmt.Errorf("the slide's relationship %s changed", id)
		}
	}
	if back != 1 || len(rb[opc.PartKey(before[i].Part)]) != len(ra[opc.PartKey(before[i].Part)])+1 {
		return fmt.Errorf("the slide has %d relationships to its notes slide, and %d in all (was %d)", back, len(rb[opc.PartKey(before[i].Part)]), len(ra[opc.PartKey(before[i].Part)]))
	}
	for srcKey, m := range rb {
		for id, tp := range m {
			if !kb[tp] && ra[srcKey][id] != tp {
				return fmt.Errorf("%s relationship %s targets %s, which is missing", srcKey, id, tp)
			}
		}
	}
	return nil
}

func TestNotesLawsFixtures(t *testing.T) {
	rep := &harness.Report{}
	c := &notesCounts{}
	decks := slideFixtures(t)
	decks["notes"] = testdeck.Notes(t)
	for _, name := range slices.Sorted(maps.Keys(decks)) {
		t.Run(name, func(t *testing.T) {
			notesSuite(1000).Check(t, decks[name], uint64(len(name)), rep)
			checkNotesCreate(t, decks[name], c)
		})
	}
	t.Logf("slide notes: %v", rep)
	t.Log(c)
	if rep.IdentityPlans == 0 || rep.InverseOK == 0 || rep.AtomicStages == 0 || rep.SequencePairs == 0 || c.created == 0 || c.atomic == 0 || c.sequenced == 0 {
		t.Fatalf("notes laws exercised nothing: %v; %v", rep, c)
	}
}

func TestNotesLawsCorpus(t *testing.T) {
	t.Parallel() // beside the other corpus suites (corpus_test.go)
	files, missing := nativeFiles(t)
	type deck struct {
		rep harness.Report
		c   notesCounts
	}
	rep := &harness.Report{}
	c := &notesCounts{}
	for _, r := range corpustest.Run(t, files, func(t *testing.T, f corpustest.File, d *deck) {
		notesSuite(3).Check(t, f.Path, uint64(len(f.Name)), &d.rep)
		checkNotesCreate(t, f.Path, &d.c)
	}) {
		rep.Add(r.Value.rep)
		c.add(r.Value.c)
	}
	t.Logf("slide notes: %v; %d manifest decks missing on disk", rep, missing)
	t.Log(c)
}
