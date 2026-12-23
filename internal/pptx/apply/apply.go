// Package apply runs a plan against a deck and builds the edit result:
// the objects the plan changed, re-projected exactly as `pptx read --json`
// shows them, the ids its aliases were bound to, the hazards the read
// model finds on the result, and the parts it touched. Writing goes
// through internal/pptx/ops only; this package reads the result back through
// the read model, which internal/pptx/ops never sees. The transaction,
// dry run and result envelope are internal/plan's; this package adds the
// slide, the units and the read-model hazards (stale-connector,
// dangling-glue, group-frame), and inset-overflow and stale-picture on the
// objects it changed.
package apply

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"slices"
	"sort"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/prop"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
)

// Options control a run: dry run, the id source and the output file
// (plan.Options), and how much of each changed object the result shows.
type Options struct {
	// DryRun builds the result without saving anything.
	DryRun bool
	// IDs supplies fresh GUIDs and the clock; nil means ids.Default().
	IDs ids.Source
	// Out is the file to write; "" writes the deck in place.
	Out string
	// ChangedIDs shows each changed object as its address only.
	ChangedIDs bool
}

// Hazard is a contradiction in the result, as the read model reports it
// (plan.Hazard). New is set when the input did not have it (same kind
// and object).
type Hazard = plan.Hazard

// Result is the edit result of a plan: the units it was read in, then
// the engine's envelope (plan.Result). Its aliases map to addresses
// (slide3/s1001), Changed holds the new and changed objects of every
// slide the plan addressed, in slide then paint order, as the JSON view
// shows them, and Deleted the removed objects' input addresses.
type Result struct {
	Units string
	plan.Result
}

// Run applies the plan text to the deck at path. Any failure leaves
// every file untouched. The error is a *cli.Error or cli.Errors with
// the contract's codes: every fault of the plan itself (found without
// the deck) together, then the first operation that does not apply.
func Run(path string, planText []byte, opt Options) (*Result, error) {
	p, err := ops.ParsePlan(planText)
	if err != nil {
		return nil, err
	}
	steps, err := p.Compile()
	if err != nil {
		return nil, err
	}
	input, err := os.ReadFile(path) //nolint:gosec // G304: the deck is the file the caller named
	if err != nil {
		return nil, cli.Errorf(cli.CodeIO, "", "read the deck: %v", err)
	}
	if e := cli.CheckBase(p.Base, input); e != nil {
		return nil, e
	}
	// The deck is opened as read opens it, so a file that is not one
	// is invalid_document saying what is wrong, before any operation
	// runs (contract section 10).
	pkg, _, err := model.Open(path)
	if err != nil {
		return nil, cli.Wrap(cli.CodeInvalidDocument, "", err)
	}
	if err := pkg.Close(); err != nil {
		return nil, cli.Errorf(cli.CodeIO, "", "close the deck: %v", err)
	}
	var txOpts []ops.Option
	if opt.IDs != nil {
		txOpts = append(txOpts, ops.WithIDs(opt.IDs))
	}
	tx, err := ops.Begin(path, txOpts...)
	if err != nil {
		return nil, cli.Wrap(cli.CodeInvalidDocument, "", err)
	}
	defer tx.Rollback()
	for i, op := range steps {
		if err := tx.Run(op); err != nil {
			return nil, opError(i, errors.Unwrap(err))
		}
	}
	var res *Result
	var piped string // the hash of what a device or a pipe is to get
	if _, err := tx.Finish(plan.Options{DryRun: opt.DryRun, IDs: opt.IDs, Out: opt.Out}, func(snap string) (*plan.Result, error) {
		res, err = result(path, snap, p, tx, opt)
		if err != nil {
			return nil, err
		}
		if opc.WritesInto(opt.Out) {
			// Not a file to read back: the snapshot has the same bytes.
			b, err := os.ReadFile(snap) //nolint:gosec // G304: the transaction's own snapshot
			if err != nil {
				return nil, err
			}
			piped = cli.Hash(b)
		}
		return &res.Result, nil
	}); err != nil {
		if errors.Is(err, plan.ErrUndeclared) {
			return nil, &cli.Error{Code: cli.CodeInternal, Message: err.Error(), Cause: err}
		}
		if _, ok := errors.AsType[*opc.PartError](err); ok {
			// A member of the input that the save must copy is too
			// damaged to copy: the input, not the caller's file system,
			// is at fault (contract sections 2 and 10).
			return nil, cli.Wrap(cli.CodeInvalidDocument, "", err)
		}
		return nil, cli.Wrap(cli.CodeIO, "", err)
	}
	res.Base = cli.Hash(input)
	if !res.DryRun {
		if len(res.Parts) == 0 {
			res.Saved, res.NewBase = "", res.Base // a no-op writes nothing
		} else if piped != "" {
			res.NewBase = piped
		} else {
			out, err := os.ReadFile(res.Saved)
			if err != nil {
				return nil, cli.Errorf(cli.CodeIO, "", "read the saved deck: %v", err)
			}
			res.NewBase = cli.Hash(out)
		}
	}
	return res, nil
}

// opError classifies the failure of operation i under the contract's
// codes.
func opError(i int, err error) *cli.Error {
	e := &cli.Error{Code: cli.CodeOperationFailed, Path: cli.Index("ops", i), Message: err.Error(), Cause: err}
	var many *text.ManyError
	var rng *text.RangeError
	var own *cli.Error
	switch {
	case errors.As(err, &own):
		// The operation classified its failure itself (the slide
		// operations), at a path relative to the operation.
		out := *own
		out.Path = cli.Join(e.Path, own.Path)
		return &out
	case errors.Is(err, opc.ErrLimit):
		return cli.Because(cli.CodeInvalidDocument, "", "the deck exceeds a safety limit", err)
	case isExplained(err):
		// A part the operation needs cannot be read (a damaged zip
		// member, XML that is not well formed): its target is
		// unreadable, refused at the operation (contract section 10).
		e.Code, e.Path = cli.CodeUnreadableTarget, e.Path+".at"
		e.Message, e.Detail = "the operation needs a part that cannot be read", cli.Explain(err)
	case errors.As(err, &many):
		e.Code, e.Matches, e.Path = cli.CodeAmbiguous, many.Matches, e.Path+".select"
		e.Hint = "give occurrence (1-based) or all"
	case errors.As(err, &rng):
		// A value outside what its type allows where the target does
		// not already hold it: refused as the plan's checks refuse it.
		field := rng.Field
		if field == "" {
			field = "html"
		}
		msg := rng.Error()
		if !strings.HasPrefix(msg, field) {
			msg = field + ": " + msg // an object.set fault names its field already
		}
		e.Code, e.Path, e.Message = cli.CodeInvalidOperation, e.Path+"."+field, msg
	case errors.Is(err, text.ErrNoMatch):
		e.Code, e.Path = cli.CodeNotFound, e.Path+".select"
	case errors.Is(err, prop.ErrNotDerived):
		// The operation needs a value of its own target that the file
		// stores unreadably: the one refusal a pre-existing defect causes.
		e.Code, e.Path, e.Detail = cli.CodeUnreadableTarget, e.Path+".at", err.Error()
		e.Message = "the target stores a value this operation needs in a form that cannot be read"
	case errors.Is(err, edit.ErrNoObject), errors.Is(err, edit.ErrBadAddress):
		e.Code = cli.CodeNotFound
		e.Hint = "addresses are as `" + cli.Spell("pptx", "read") + "` shows them, such as slide3/s17"
	}
	return e
}

// isExplained reports whether err's chain holds an error that says in
// words what is wrong with a part of the input (opc.PartError,
// opc.ContentTypesError).
func isExplained(err error) bool {
	_, ok := errors.AsType[cli.Explainer](err)
	return ok
}

// readSlide reads one slide of a deck file through the read model.
func readSlide(path, slide string) (*model.Slide, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, err
	}
	part, err := d.ResolveSlide(slide)
	if err != nil {
		return nil, err
	}
	return d.ReadSlide(part)
}

// result builds the edit result comparing input and output decks.
func result(in, out string, p *ops.Plan, tx *ops.Tx, opt Options) (*Result, error) {
	res := &Result{Units: p.Units, Result: plan.NewResult()}
	res.DryRun = true
	gone := map[string]bool{}
	for _, s := range tx.DeletedSlides() {
		gone[ascii.Lower(s)] = true
	}
	// Slides slide.duplicate made are new: the input has no objects of
	// theirs to compare, so changed lists each as a slide (below), and
	// their hazards are the output's. One a later operation deleted
	// leaves the result altogether.
	made := map[string]bool{}
	var created []string
	for _, s := range tx.CreatedSlides() {
		made[ascii.Lower(s)] = true
		if !gone[ascii.Lower(s)] {
			created = append(created, s)
		}
	}
	for a, addr := range tx.Aliases() {
		slide, _, _ := strings.Cut(addr, "/")
		if gone[ascii.Lower(slideName(slide))] {
			continue // an alias to an object on a deleted slide leaves aliases
		}
		res.Aliases[a] = addr
	}
	var hzPre, hzPost []Hazard
	// cellEqs are the equations of the table cells row and column
	// deletes removed; listed holds each equation address deleted lists,
	// once.
	var cellEqs []string
	listed := map[string]bool{}
	// present holds the object ids of every slide read after the plan,
	// by slide: an alias to an object a later operation deleted leaves
	// aliases, as one on a deleted slide does.
	present := map[string]map[string]bool{}
	for _, slide := range created {
		post, err := readSlide(out, slide)
		if err != nil {
			return nil, err
		}
		present[ascii.Lower(slideName(slide))] = objectIDs(post)
		hzPost = append(hzPost, hazards(post)...)
	}
	for _, slide := range p.Slides() {
		if made[ascii.Lower(slideName(slide))] {
			continue // a new slide: listed whole, its hazards above
		}
		if gone[ascii.Lower(slideName(slide))] {
			// Changes an earlier operation made on a slide a later one
			// deleted leave changed, deleted and hazards: the slide's
			// address is in deleted.
			continue
		}
		pre, err := readSlide(in, slide)
		if err != nil {
			return nil, err
		}
		post, err := readSlide(out, slide)
		if err != nil {
			return nil, err
		}
		before := map[string]*model.Object{}
		for _, o := range pre.Objects {
			before[o.ID] = o
		}
		after := objectIDs(post)
		present[ascii.Lower(slideName(slide))] = after
		moved := reordered(pre, post)
		vo := view.Options{Units: p.Units, Slide: post.Name}
		for _, o := range post.Objects {
			b := before[o.ID]
			if b != nil && !moved[o.ID] {
				same, err := readsSame(b, o, post.Name)
				if err != nil {
					return nil, err
				}
				if same {
					continue
				}
			}
			if b != nil {
				hzPre = append(hzPre, insetHazards(pre.Name, b)...)
			}
			hzPost = append(hzPost, insetHazards(post.Name, o)...)
			var j []byte
			if opt.ChangedIDs {
				j, err = json.Marshal(post.Name + "/" + o.ID)
			} else {
				j, err = view.ObjectJSON(o, vo)
			}
			if err != nil {
				return nil, err
			}
			res.Changed = append(res.Changed, j)
		}
		for _, o := range pre.Objects {
			if !after[o.ID] {
				res.Deleted = append(res.Deleted, pre.Name+"/"+o.ID)
			} else {
				eqs, err := deletedCellEquations(tx, pre, o)
				if err != nil {
					return nil, err
				}
				cellEqs = append(cellEqs, eqs...)
			}
		}
		hzPre = append(hzPre, hazards(pre)...)
		hzPost = append(hzPost, hazards(post)...)
	}
	for a, addr := range res.Aliases {
		slide, id, _ := strings.Cut(addr, "/")
		if ids, ok := present[ascii.Lower(slide)]; ok && id != "" && !ids[id] {
			// A slide alias ($name, no object id) stays while its slide does.
			delete(res.Aliases, a)
		}
	}
	kept := slices.Clone(created)
	for _, slide := range p.Slides() {
		if s := slideName(slide); !made[ascii.Lower(s)] && !gone[ascii.Lower(s)] {
			kept = append(kept, s)
		}
	}
	copies, err := copiesOf(in, tx, kept)
	if err != nil {
		return nil, err
	}
	hzPost = append(hzPost, stalePictures(tx, present)...)
	res.Hazards = plan.MarkNew(hzPre, hzPost, copies.created())
	if err := nameSources(in, copies, res.Hazards); err != nil {
		return nil, err
	}
	for _, s := range tx.DeletedSlides() {
		if !made[ascii.Lower(s)] {
			res.Deleted = append(res.Deleted, s)
		}
	}
	for _, e := range append(tx.DeletedEquations(), cellEqs...) {
		if !listed[e] {
			listed[e] = true
			res.Deleted = append(res.Deleted, e)
		}
	}
	restructured := len(tx.MovedSlides())+len(tx.DeletedSlides())+len(tx.CreatedSlides()) > 0
	moved, err := slideChanges(in, out, restructured, tx.NotedSlides(), created, opt)
	if err != nil {
		return nil, err
	}
	res.Changed = append(res.Changed, moved...)
	return res, nil
}

// objectIDs returns the ids of every object of slide s.
func objectIDs(s *model.Slide) map[string]bool {
	ids := make(map[string]bool, len(s.Objects))
	for _, o := range s.Objects {
		ids[o.ID] = true
	}
	return ids
}

// slideName returns the slide address an operation's slide argument
// names: slide3 for slide3, slide3.xml or /ppt/slides/slide3.xml.
func slideName(arg string) string { return model.ShortName(arg) }

// slideChanges returns the changed entries of the slides whose index
// differs between the input and the output, when the plan reordered,
// added or deleted slides (rulings R1 and A4: slide.reorder, slide.add,
// slide.duplicate and slide.delete alike), of the slides slide.set_speaker_notes
// wrote whose notes read differently, and of the slides slide.duplicate
// or slide.add created, in the output's order, each once: as `pptx read`
// lists it ({index, slide, part, title, objects, speaker_notes}), or its address
// with ChangedIDs.
func slideChanges(in, out string, restructured bool, noted, created []string, opt Options) ([]json.RawMessage, error) {
	if !restructured && len(noted) == 0 && len(created) == 0 {
		return nil, nil
	}
	index := func(path string) (map[string]int, *model.Deck, func(), error) {
		p, err := opc.Open(path)
		if err != nil {
			return nil, nil, nil, err
		}
		d, err := model.OpenDeck(p)
		if err != nil {
			p.Close()
			return nil, nil, nil, err
		}
		m := map[string]int{}
		for i, s := range d.Slides {
			m[ascii.Lower(model.ShortName(s))] = i + 1
		}
		return m, d, func() { p.Close() }, nil
	}
	before, din, closeIn, err := index(in)
	if err != nil {
		return nil, err
	}
	defer closeIn()
	after, d, closeOut, err := index(out)
	if err != nil {
		return nil, err
	}
	defer closeOut()
	isNew, notesSet := map[string]bool{}, map[string]bool{}
	for _, n := range created {
		isNew[ascii.Lower(n)] = true
	}
	for _, n := range noted {
		notesSet[ascii.Lower(n)] = true
	}
	var res []json.RawMessage
	for i, part := range d.Slides {
		k := ascii.Lower(model.ShortName(part))
		changed := isNew[k] || before[k] > 0 && before[k] != after[k]
		if !changed && notesSet[k] && before[k] > 0 {
			pre, err := din.Notes(din.Slides[before[k]-1])
			if err != nil {
				return nil, err
			}
			post, err := d.Notes(part)
			if err != nil {
				return nil, err
			}
			changed = pre != post
		}
		if !changed {
			continue
		}
		var j []byte
		if opt.ChangedIDs {
			j, err = cli.Marshal(model.ShortName(part))
		} else {
			var info model.SlideInfo
			if info, err = d.Info(part); err != nil {
				// A slide the reader cannot read moved: what can be
				// derived is shown, as read leaves the rest out
				// (contract section 10).
				info = model.SlideInfo{Part: part, Name: model.ShortName(part), Unreadable: true}
			}
			j, err = view.SlideEntryJSON(i+1, info)
		}
		if err != nil {
			return nil, err
		}
		res = append(res, j)
	}
	return res, nil
}

// readsSame reports whether an object of the input and the same object
// of the output read the same (rulings R1, A3): their `read --detail
// full` entries, in EMU, are equal but for z, the paint position, whose
// change is judged by reordered instead (an object a plan adds in front
// shifts every z behind it without changing those objects). A group's
// member whose parent or box reads differently is therefore changed,
// though its own bytes are not.
//
// An object outside any group and not a connector reads only its own
// bytes and the layout, master and theme parts, which no operation
// writes, so equal bytes read the same without rendering the entries
// (on a 1000-object slide, rendering every object's entry twice for an
// object.set on one doubled apply's bytes). A group member's entry also
// reads its ancestors (parent, box) and a connector's its glue targets
// (from_glue reads "#17:3" once s17 is gone): those are always rendered.
// TestResultMatchesReadCorpus checks the shortcut against the rendered
// entries.
func readsSame(pre, post *model.Object, slide string) (bool, error) {
	if pre.Parent == "" && post.Parent == "" && pre.Conn == nil && post.Conn == nil && pre.Kind == post.Kind && bytes.Equal(pre.XML(), post.XML()) {
		return true, nil
	}
	a, b := *pre, *post
	a.Z, b.Z = 0, 0
	o := view.Options{Detail: view.Full, Units: "emu", Slide: slide}
	x, err := view.ObjectJSON(&a, o)
	if err != nil {
		return false, err
	}
	y, err := view.ObjectJSON(&b, o)
	if err != nil {
		return false, err
	}
	return bytes.Equal(x, y), nil
}

// reordered returns the objects (present before and after) whose paint
// order relative to the others changed: those outside a longest run kept
// in order.
func reordered(pre, post *model.Slide) map[string]bool {
	pos := map[string]int{}
	for i, o := range pre.Objects {
		pos[o.ID] = i
	}
	var ids []string
	var seq []int
	for _, o := range post.Objects {
		if p, ok := pos[o.ID]; ok {
			ids = append(ids, o.ID)
			seq = append(seq, p)
		}
	}
	keep := lis(seq)
	out := map[string]bool{}
	for i, id := range ids {
		if !keep[i] {
			out[id] = true
		}
	}
	return out
}

// lis marks the indices of one longest increasing subsequence of seq: of
// those that end first, the one whose every entry comes earliest before
// the next.
func lis(seq []int) map[int]bool {
	// runs[k] are the indices whose longest run up to them has k+1
	// entries. Along one of them seq never grows, and their last entries
	// grow with k, so both searches are binary.
	var runs [][]int
	prev := make([]int, len(seq))
	for i, x := range seq {
		k := sort.Search(len(runs), func(k int) bool { r := runs[k]; return seq[r[len(r)-1]] >= x })
		prev[i] = -1
		if k > 0 {
			r := runs[k-1]
			prev[i] = r[sort.Search(len(r), func(j int) bool { return seq[r[j]] < x })]
		}
		if k == len(runs) {
			runs = append(runs, nil)
		}
		runs[k] = append(runs[k], i)
	}
	out := map[int]bool{}
	if len(runs) > 0 {
		for i := runs[len(runs)-1][0]; i >= 0; i = prev[i] {
			out[i] = true
		}
	}
	return out
}

// insetHazards returns the inset-overflow hazard of an object whose text
// insets leave no room for text: left + right at least the box width, or
// top + bottom at least its height (both in slide space). It is checked
// only on objects a plan changed, so it is reported at apply time, never
// by read; an object whose box or any inset is not derived has none.
func insetHazards(slide string, o *model.Object) []Hazard {
	t := o.Text
	if t == nil || o.Box == nil {
		return nil
	}
	for _, v := range t.Insets {
		if v == nil {
			return nil
		}
	}
	pt := func(e float64) string { return derive.FormatNum(e / model.EMUPerPoint) }
	l, tp, r, b := *t.Insets[0], *t.Insets[1], *t.Insets[2], *t.Insets[3]
	var why []string
	if l+r >= o.Box.W {
		why = append(why, fmt.Sprintf("left + right insets %s + %s pt >= width %s pt", pt(l), pt(r), pt(o.Box.W)))
	}
	if tp+b >= o.Box.H {
		why = append(why, fmt.Sprintf("top + bottom insets %s + %s pt >= height %s pt", pt(tp), pt(b), pt(o.Box.H)))
	}
	if why == nil {
		return nil
	}
	return []Hazard{{Kind: "inset-overflow", ID: slide + "/" + o.ID, Detail: strings.Join(why, "; ") + ": no room for text (insets are [left, top, right, bottom], not CSS order)"}}
}

// stalePictures returns the stale-picture hazards of a plan: the objects,
// among those present (ids by lower-case slide), whose text the plan
// changed while the picture that stands for it in programs that cannot show
// its equations stays as it was. Only the plan knows, so read never reports
// one.
func stalePictures(tx *ops.Tx, present map[string]map[string]bool) []Hazard {
	var out []Hazard
	for _, at := range tx.StalePictures() {
		slide, id, _ := strings.Cut(at, "/")
		if present[ascii.Lower(slide)][id] {
			out = append(out, Hazard{Kind: "stale-picture", ID: at, Detail: "the picture that programs without equation support show instead of the text still shows the text as it was"})
		}
	}
	return out
}

// hazards returns the read model's hazards on a slide.
func hazards(s *model.Slide) []Hazard {
	out := make([]Hazard, 0, len(s.Hazards))
	for _, h := range s.Hazards {
		out = append(out, Hazard{Kind: h.Kind, ID: s.Name + "/" + h.ID, Detail: h.Detail})
	}
	return out
}

// JSON writes the result with one key per line, base and units first,
// and each changed object and hazard on its own line, like the JSON view.
func (r *Result) JSON() ([]byte, error) {
	return r.Result.JSON(plan.Field{Key: "units", Value: r.Units})
}
