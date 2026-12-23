// Package apply runs a vsdx plan on a drawing: the transaction through
// the edit layer, each op in order, the integrity gate on what the plan
// changed, the recalculation policy of decision (c), and the edit
// result with changed objects read back through internal/vsdx/read.
package apply

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"reflect"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/integrity"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Options control a run, as xlsx apply's.
type Options struct {
	DryRun     bool
	Out        string
	ChangedIDs bool
	IDs        ids.Source
}

// Run runs plan p (from ops.ParsePlan) against the drawing at path and
// returns the edit result. Errors are *cli.Error with the contract's
// codes.
func Run(path string, p *ops.Plan, opt Options) (*plan.Result, error) {
	if p == nil {
		return nil, cli.Errorf(cli.CodeInvalidPlan, "", "the plan did not decode")
	}
	// The document-independent html pass: every html field is parsed
	// against the vsdx text grammar before the drawing is read, and
	// all faults come back together (chunk CC5).
	errs := ops.CheckHTML(p)
	// Image files are read and checked with the rest of the plan,
	// before the document opens (docs/contract.md §3, Pictures).
	errs = append(errs, ops.CheckImages(p)...)
	if len(errs) > 0 {
		return nil, errs
	}
	input, err := os.ReadFile(path) //nolint:gosec // G304: the caller's own argument
	if err != nil {
		return nil, cli.Errorf(cli.CodeIO, "", "read the drawing: %v", err)
	}
	if e := cli.CheckBase(p.Base, input); e != nil {
		return nil, e
	}
	inputRecalc, inputFindings, err := inputFacts(input)
	if err != nil {
		return nil, err
	}
	tx, ws, err := begin(path, opt)
	if err != nil {
		return nil, err
	}
	defer tx.Rollback()

	res := plan.NewResult()
	res.Base = cli.Hash(input)
	res.DryRun = opt.DryRun
	firstOp := map[string]int{}
	seenPart := map[string]bool{}
	changed := make([]string, 0)
	changedSeen := map[string]bool{}
	deleted := make([]string, 0)
	dead := map[string]bool{}
	staleDetail := ""
	staleOp := -1
	for i, spec := range p.Ops {
		def, ok := opDefOf(spec)
		var name string
		if ok {
			name = def.Name
			if !def.Implemented() {
				return nil, cli.Errorf(cli.CodeOperationFailed, cli.Index("ops", i), "%s is not implemented", name)
			}
		} else {
			name = "test"
		}
		alias := opAs(spec)
		if alias != "" {
			if _, dup := res.Aliases[alias]; dup {
				return nil, cli.Errorf(cli.CodeOperationFailed, cli.Join(cli.Index("ops", i), "as"), "the alias $%s is already defined by an earlier operation", alias)
			}
		}
		runner, ok := spec.(ops.Runner)
		if !ok {
			return nil, cli.Errorf(cli.CodeInternal, cli.Index("ops", i), "%s does not run", name)
		}
		_, renames := spec.(*ops.PageRenameSpec)
		ws.OnlyRenames(renames)
		var asAddr string
		var ch, del []string
		var stale string
		if err := tx.Run(name, func() error {
			a, c, d, s, e := runner.Run(ws, res.Aliases, p.Units, tx.IDs())
			asAddr, ch, del, stale = a, c, d, s
			return e
		}); err != nil {
			return nil, opRefusal(i, unwrapRun(err))
		}
		if alias != "" {
			if asAddr == "" {
				return nil, cli.Errorf(cli.CodeInternal, cli.Index("ops", i), "%s created nothing for alias $%s", name, alias)
			}
			res.Aliases[alias] = asAddr
		}
		// Collect changed addresses once each, in first-change order:
		// an op repeating an earlier address neither duplicates it
		// in the result nor moves it from its first change.
		for _, a := range ch {
			if !changedSeen[a] {
				changedSeen[a] = true
				changed = append(changed, a)
			}
		}
		deleted = append(deleted, del...)
		markDeadAliases(res.Aliases, del, dead)
		if stale != "" && staleDetail == "" {
			staleDetail = stale
			staleOp = i
		}
		if err := noteParts(ws.Package(), seenPart, firstOp, i); err != nil {
			return nil, err
		}
	}
	// What the plan wrote and then set back reads as the input's
	// again: settle it to the input's bytes, and take back the cells
	// and root declarations it made that nothing needs (R2).
	if err := ops.SettleCells(ws, p.Units == "in"); err != nil {
		return nil, fmt.Errorf("apply: settle cells: %w", err)
	}
	if err := ws.Core().DropUnusedRootNamespaces(); err != nil {
		return nil, fmt.Errorf("apply: root namespaces: %w", err)
	}
	// A plan that leaves every part as the input had it (a dynamic
	// connector made and deleted again) left no value stale: it asks
	// for no recalculation, so it stays a no-op.
	if staleDetail != "" {
		before, err := ws.Package().ChangedParts()
		if err != nil {
			return nil, fmt.Errorf("apply: changed parts: %w", err)
		}
		if len(before) == 0 {
			staleDetail = ""
		}
	}
	if staleDetail != "" {
		if _, err := ws.SetRecalcDocument(); err != nil {
			if !errors.Is(err, edit.ErrCustomUnreadable) {
				return nil, opRefusal(staleOp, err)
			}
			staleDetail = "RecalcDocument not set: " + strings.TrimPrefix(ws.CustomPart(), "/") + " cannot be read"
		}
		if err := noteParts(ws.Package(), seenPart, firstOp, staleOp); err != nil {
			return nil, err
		}
	}
	// The parts whose bytes differ from the input's now: a part an
	// earlier op changed and a later one restored (an object or page
	// made and deleted again) is not one, and a plan that leaves every
	// part as it was writes nothing.
	finalParts, err := ws.Package().ChangedParts()
	if err != nil {
		return nil, fmt.Errorf("apply: changed parts: %w", err)
	}
	if len(finalParts) == 0 {
		dropAliases(res.Aliases, dead)
		return netNothing(tx, &res, opt), nil
	}
	parts := make([]string, 0, len(finalParts))
	for _, part := range finalParts {
		parts = append(parts, opc.PartKey(part))
	}
	slices.Sort(parts)
	res.Parts = parts
	if res.Deleted, err = inputDeleted(input, res.Base, p.Units, deleted); err != nil {
		return nil, err
	}
	copies, err := copyPairs(ws, parts)
	if err != nil {
		return nil, cli.Errorf(cli.CodeInternal, "", "%v", err)
	}
	origins := copyOrigins(ws, copies)
	made, err := createdShapes(ws, parts)
	if err != nil {
		return nil, cli.Errorf(cli.CodeInternal, "", "%v", err)
	}

	deadRefs := ws.DeadReferences()
	var sealedBytes []byte
	var gateErr error
	var carried []integrity.Carried
	unchanged := false
	_, err = tx.FinishSealed(plan.Options{DryRun: opt.DryRun, Out: opt.Out}, func(sealed []byte) (*plan.Result, error) {
		if bytes.Equal(sealed, input) {
			// Every part the plan changed is back to the input's bytes
			// (a copy a later operation deleted): nothing is written (R2).
			unchanged = true
			return nil, errUnchanged
		}
		introduced, kept, gateErrInner := gateFindings(inputFindings, sealed, parts, copies)
		carried = kept
		if gateErrInner != nil {
			gateErr = gateErrInner
			return nil, gateErrInner
		}
		if len(introduced) != 0 {
			gateErr = &gateFailure{introduced: introduced}
			return nil, gateErr
		}
		sealedBytes = sealed
		res.Deleted = outputLacks(sealed, res.Base, p.Units, res.Deleted)
		if err := finishUnits(&res, input, sealed, p.Units, res.Base, changed, opt.ChangedIDs, made, origins); err != nil {
			return nil, err
		}
		res.Hazards = append(res.Hazards, carriedHazards(carried)...)
		for _, d := range deadRefs {
			res.Hazards = append(res.Hazards, plan.Hazard{Kind: "dead-reference", ID: d.At, Detail: d.Detail(), New: true})
		}
		return &res, nil
	})
	if unchanged {
		return netNothing(tx, &res, opt), nil
	}
	if gateErr != nil {
		if gf, ok := errors.AsType[*gateFailure](gateErr); ok {
			return nil, invalidOutput(gf.introduced, firstOp)
		}
		return nil, invalidOutput(nil, firstOp)
	}
	if err != nil {
		return nil, commitError(err)
	}
	tx.Rollback()
	if !opt.DryRun {
		res.NewBase = cli.Hash(sealedBytes)
		if res.Saved == "" {
			res.Saved = path
			if opt.Out != "" {
				res.Saved = opt.Out
			}
		}
	}
	if staleDetail != "" {
		res.Hazards = append([]plan.Hazard{{Kind: "stale-values", ID: "document", Detail: staleDetail, New: !inputRecalc}}, res.Hazards...)
	}
	dropAliases(res.Aliases, dead)
	return &res, nil
}

// ResultJSON writes res as the vsdx apply or create result JSON (chunk
// CC9, contract section 4): when units is the plan's units it is
// echoed after base, and for a create result (whose Base is empty)
// after new_base, as pptx does; with empty units it is res.JSON().
func ResultJSON(res *plan.Result, units string, create bool) ([]byte, error) {
	if units == "" {
		return res.JSON()
	}
	if !create || res.NewBase == "" {
		return res.JSON(plan.Field{Key: "units", Value: units})
	}
	// plan.Result.JSON puts head fields before new_base, so a create
	// result's new_base is handed back as the first head field and
	// its own is cleared for the call, then restored.
	newBase := res.NewBase
	res.NewBase = ""
	b, err := res.JSON(plan.Field{Key: "new_base", Value: newBase}, plan.Field{Key: "units", Value: units})
	res.NewBase = newBase
	return b, err
}

// inputFacts returns whether the input asks Visio to recalculate on
// open and every integrity finding in it, opening input with the safety
// limits.
func inputFacts(input []byte) (bool, []integrity.Finding, error) {
	pkg, err := opc.OpenBytes(input, opc.DefaultLimits())
	if err != nil {
		return false, nil, openRefusal(err)
	}
	defer pkg.Close()
	d, err := doc.Open(pkg)
	if err != nil {
		return false, nil, openRefusal(err)
	}
	findings, err := integrity.Check(pkg)
	if err != nil {
		return false, nil, cli.Because(cli.CodeInvalidDocument, "", "the file cannot be opened as a drawing", err)
	}
	return d.Recalc, findings, nil
}

// begin opens path as a plan transaction with the edit layer as its
// workspace and the transaction id source from opt.
func begin(path string, opt Options) (*plan.Tx, *edit.Workspace, error) {
	var txOpts []plan.Option
	if opt.IDs != nil {
		txOpts = append(txOpts, plan.WithIDs(opt.IDs))
	}
	ws, err := edit.Begin(path, txOpts...)
	if err != nil {
		return nil, nil, openRefusal(err)
	}
	return ws.Tx(), ws, nil
}

// openRefusal maps a failure to open the package or its drawing.
func openRefusal(err error) error {
	if ce, ok := errors.AsType[*cli.Error](err); ok {
		return ce
	}
	if _, ok := errors.AsType[*os.PathError](err); ok {
		return cli.Errorf(cli.CodeIO, "", "read the drawing: %v", err)
	}
	// opc's words, as read and the other tools give them (rule R7).
	return cli.Wrap(cli.CodeInvalidDocument, "", err)
}

// unwrapRun takes the op's own error back out of plan.Tx.Run's wrapping.
func unwrapRun(err error) error { return err }

// opRefusal maps op i's error: a *cli.Error is the contract error at
// ops[i] or ops[i].<field>; an edit not-found or unreadable error is
// not_found or unreadable_target at ops[i], as is a content types
// stream an op must register a part in and cannot; a page with no free
// shape ID is operation_failed at ops[i]; anything else is internal.
func opRefusal(i int, err error) error {
	path := cli.Index("ops", i)
	if ce, ok := errors.AsType[*cli.Error](err); ok {
		full := path
		if ce.Path != "" {
			full = cli.Join(path, ce.Path)
		}
		e := cli.Errorf(ce.Code, full, "%s", ce.Message)
		e.Detail = ce.Detail
		e.Hint = ce.Hint
		e.Matches = ce.Matches
		e.Cause = ce.Cause
		return e
	}
	if errors.Is(err, opc.ErrLimit) {
		return cli.Because(cli.CodeInvalidDocument, "", "the drawing exceeds a safety limit", err)
	}
	if errors.Is(err, edit.ErrNotFound) {
		e := cli.Errorf(cli.CodeNotFound, path, "%v", err)
		e.Hint = "addresses are as `" + cli.Spell("vsdx", "read") + "` shows them, such as page0/s1"
		return e
	}
	if u, ok := errors.AsType[*edit.Unreadable](err); ok {
		e := cli.Errorf(cli.CodeUnreadableTarget, path, "%s cannot be edited safely", u.Target)
		e.Detail = u.Detail
		return e
	}
	if ct, ok := errors.AsType[*opc.ContentTypesError](err); ok {
		// An op that must register a part in a content types stream the
		// input has broken refuses at the op (contract section 10, rule
		// R7), as in xlsx and pptx.
		e := cli.Errorf(cli.CodeUnreadableTarget, path, "the package's content types cannot be edited safely")
		e.Detail = ct.Detail()
		return e
	}
	if x, ok := errors.AsType[*edit.ShapeIDsExhausted](err); ok {
		return cli.Errorf(cli.CodeOperationFailed, path, "%s", x.Reason())
	}
	return cli.Errorf(cli.CodeInternal, path, "%v", err)
}

// commitError maps a failure to write the sealed bytes.
func commitError(err error) error {
	if errors.Is(err, opc.ErrChangedOnDisk) {
		return cli.Errorf(cli.CodeIO, "", "the drawing changed on disk while the plan ran; nothing was written")
	}
	if _, ok := errors.AsType[*os.PathError](err); ok {
		return cli.Wrap(cli.CodeIO, "", err)
	}
	if _, ok := errors.AsType[*opc.PartError](err); ok {
		// A member of the input the save must copy is too damaged to
		// copy: the input is at fault (contract sections 2 and 10).
		return cli.Wrap(cli.CodeInvalidDocument, "", err)
	}
	return err
}

// opDefOf returns the op table entry of spec, by its Spec type.
func opDefOf(spec ops.Spec) (*ops.OpDef, bool) {
	t := reflect.TypeOf(spec)
	if t == nil {
		return nil, false
	}
	for i := range ops.Ops {
		def := &ops.Ops[i]
		if def.New == nil {
			continue
		}
		if reflect.TypeOf(def.New()) == t {
			return def, true
		}
	}
	return nil, false
}

// opAs returns the `as` alias of spec, or "" when it has none.
func opAs(spec ops.Spec) string {
	v := reflect.ValueOf(spec)
	if v.Kind() == reflect.Pointer && !v.IsNil() {
		v = v.Elem()
	}
	if v.Kind() != reflect.Struct {
		return ""
	}
	f := v.FieldByName("As")
	if !f.IsValid() || f.Kind() != reflect.String {
		return ""
	}
	return f.String()
}

// noteParts records the first op that changed each new part of pkg,
// for invalid_output's path.
func noteParts(pkg *opc.Package, seen map[string]bool, firstOp map[string]int, i int) error {
	newParts, err := pkg.ChangedPartsExcept(func(name string) bool { return seen[opc.PartKey(name)] })
	if err != nil {
		return fmt.Errorf("apply: changed parts: %w", err)
	}
	for _, part := range newParts {
		key := opc.PartKey(part)
		if !seen[key] {
			seen[key] = true
			firstOp[key] = i
		}
	}
	return nil
}

// gateFailure is the refusal of a plan whose output has a finding its
// input lacks.
type gateFailure struct {
	introduced []integrity.Finding
}

// Error returns the refusal sentence.
func (g *gateFailure) Error() string { return "the edit would damage the drawing" }

// errUnchanged stops the commit of a plan whose output is the input's
// bytes (netNothing).
var errUnchanged = errors.New("apply: the plan changes nothing")

// netNothing ends a plan that leaves the drawing as it was: the
// transaction is rolled back, nothing is written, and res lists no
// change, deletion, hazard or part (ruling R2).
func netNothing(tx *plan.Tx, res *plan.Result, opt Options) *plan.Result {
	tx.Rollback()
	if !opt.DryRun {
		res.NewBase = res.Base
	}
	res.Changed = []json.RawMessage{}
	res.Deleted = []string{}
	res.Hazards = []plan.Hazard{}
	res.Parts = []string{}
	return res
}

// gateFindings returns the findings of sealed on changed parts that the
// input lacks, scoped to the changed parts, and the findings carried
// into copies (copies: copy to source, copyPairs), which a copy may
// hold as often as its source held them in the input
// (integrity.Gate).
func gateFindings(inputFindings []integrity.Finding, sealed []byte, changed []string, copies map[integrity.ShapeRef]integrity.ShapeRef) ([]integrity.Finding, []integrity.Carried, error) {
	pkg, err := opc.OpenBytes(sealed, opc.DefaultLimits())
	if err != nil {
		return nil, nil, err
	}
	defer pkg.Close()
	output, err := integrity.Check(pkg)
	if err != nil {
		return nil, nil, err
	}
	introduced, carried := integrity.Gate(inputFindings, output, changed, copies)
	return introduced, carried, nil
}

// invalidOutput is the refusal of a plan whose output has a finding its
// input lacks: path the op that first changed the part, detail the finding.
func invalidOutput(introduced []integrity.Finding, firstOp map[string]int) error {
	op := -1
	if len(introduced) == 0 {
		path := "ops"
		return cli.Errorf(cli.CodeInvalidOutput, path, "the plan would damage the drawing")
	}
	for _, f := range introduced {
		i, ok := firstOp[opc.PartKey(f.Part)]
		if !ok || (op >= 0 && i != op) {
			op = -1
			break
		}
		op = i
	}
	path := "ops"
	if op >= 0 {
		path = cli.Index("ops", op)
	}
	e := cli.Errorf(cli.CodeInvalidOutput, path, "the plan would damage the drawing")
	f := introduced[0]
	e.Detail = fmt.Sprintf("%s in %s: %s", f.Kind, f.Part, f.Detail)
	return e
}

// hazardJSON is one page hazard as read shows it.
type hazardJSON struct {
	Kind   string `json:"kind"`
	ID     string `json:"id"`
	Detail string `json:"detail"`
}

// pageForChanged is the part of a page JSON the edit result reads: its
// objects and hazards, as raw messages so each keeps read's key order.
type pageForChanged struct {
	Layers  []objectID        `json:"layers"`
	Objects []json.RawMessage `json:"objects"`
	Hazards []json.RawMessage `json:"hazards"`
	Notes   []struct {
		At string `json:"at"`
	} `json:"notes"`
}

// objectID reads the id (and parent) of one object JSON.
type objectID struct {
	ID     string `json:"id"`
	Parent string `json:"parent"`
}

// objectProps reads the props of one object JSON.
type objectProps struct {
	Props []json.RawMessage `json:"props"`
}

// finishUnits fills res.Changed from changed, read back from sealed
// (the package as the plan leaves it), and res.Hazards from the hazards
// of the changed pages in input and sealed, marked new with plan.MarkNew
// (every hazard on a shape of made, the shapes the plan created, is new)
// and, for the copies of origins, their source named by markCopies
// (ruling C21).
func finishUnits(res *plan.Result, input, sealed []byte, units, base string, changed []string, changedIDs bool, made map[string]bool, origins map[string]copyOrigin) error {
	res.Changed = make([]json.RawMessage, 0, len(changed))
	if len(changed) == 0 {
		res.Hazards = []plan.Hazard{}
		return nil
	}
	summary, err := read.Document(sealed, base)
	if err != nil {
		return err
	}
	pageEntries := map[string]read.PageEntry{}
	for _, e := range summary.Pages {
		pageEntries[e.ID] = e
	}
	pages := map[string]bool{}
	for _, a := range changed {
		if addr, err := vsd.Parse(a); err == nil {
			pages[containerOf(addr)] = true
		}
	}
	outObjects := map[string]map[string]json.RawMessage{}
	outParts, inParts := map[string]*pageParts{}, map[string]*pageParts{}
	unreadPages := map[string]bool{}
	outProps := map[string]json.RawMessage{}
	var outHazards, inHazards []plan.Hazard
	addrs := slices.Sorted(maps.Keys(pages))
	err = eachPage(sealed, base, units, addrs, func(pageAddr string, out *pageParts, outErr error) {
		if outErr == nil {
			outParts[pageAddr] = out
			outObjects[pageAddr] = out.objects
			maps.Copy(outProps, out.props)
			outHazards = append(outHazards, out.hazards...)
		} else if !isNotFound(outErr) {
			unreadPages[pageAddr] = true
		}
	})
	if err != nil {
		return err
	}
	err = eachPage(input, base, units, addrs, func(pageAddr string, in *pageParts, inErr error) {
		if inErr == nil {
			inParts[pageAddr] = in
			inHazards = append(inHazards, in.hazards...)
		}
	})
	if err != nil {
		return err
	}
	res.Hazards = plan.MarkNew(inHazards, outHazards, made)
	markCopies(res.Hazards, inHazards, origins)
	changed = withDescendants(changed, outParts, inParts)
	for _, a := range changed {
		addr, err := vsd.Parse(a)
		if err != nil {
			continue
		}
		switch addr.Kind {
		case vsd.KindPage:
			entry, ok := pageEntries[a]
			if !ok {
				continue
			}
			if changedIDs {
				b, err := cli.Marshal(a)
				if err != nil {
					return err
				}
				res.Changed = append(res.Changed, b)
				continue
			}
			b, err := cli.Marshal(entry)
			if err != nil {
				return err
			}
			res.Changed = append(res.Changed, b)
		case vsd.KindShape:
			raw, ok := outObjects[containerOf(addr)][a]
			if !ok {
				if !unreadable(a, a, addr, outParts, unreadPages) {
					continue
				}
				raw, err = unreadEntry(a, changedIDs)
				if err != nil {
					return err
				}
				res.Changed = append(res.Changed, raw)
				continue
			}
			if changedIDs {
				b, err := cli.Marshal(a)
				if err != nil {
					return err
				}
				res.Changed = append(res.Changed, b)
				continue
			}
			res.Changed = append(res.Changed, raw)
		case vsd.KindProp:
			raw, ok := outProps[a]
			if !ok {
				shape := vsd.ShapeID(containerOf(addr), addr.Shape, addr.Dup)
				if !unreadable(a, shape, addr, outParts, unreadPages) {
					continue
				}
				raw, err = unreadEntry(a, changedIDs)
				if err != nil {
					return err
				}
				res.Changed = append(res.Changed, raw)
				continue
			}
			if changedIDs {
				b, err := cli.Marshal(a)
				if err != nil {
					return err
				}
				res.Changed = append(res.Changed, b)
				continue
			}
			res.Changed = append(res.Changed, raw)
		}
	}
	if res.Hazards == nil {
		res.Hazards = []plan.Hazard{}
	}
	return nil
}

// unreadable reports whether the changed unit a (in shape, its own
// address for a shape) is absent from the read-back because read
// cannot show it, not because the plan removed it: its page cannot be
// read (unreadPages), or read left the shape (or the unit) out with a
// note at its address (contract §10).
func unreadable(a, shape string, addr vsd.Address, out map[string]*pageParts, unreadPages map[string]bool) bool {
	page := containerOf(addr)
	if unreadPages[page] {
		return true
	}
	pp := out[page]
	return pp != nil && (pp.noted[shape] || pp.noted[a])
}

// unreadEntry is the changed entry of a unit the read-back cannot
// show: its address with --changed ids, else {"id"} alone.
func unreadEntry(a string, changedIDs bool) (json.RawMessage, error) {
	if changedIDs {
		return cli.Marshal(a)
	}
	return cli.Marshal(struct {
		ID string `json:"id"`
	}{a})
}

// isNotFound reports whether err is a not_found refusal: the page the
// read-back asked for is gone (the plan deleted it), not unreadable.
func isNotFound(err error) bool {
	ce, ok := errors.AsType[*cli.Error](err)
	return ok && ce.Code == cli.CodeNotFound
}

// containerOf returns the page or master address holding addr.
func containerOf(addr vsd.Address) string {
	if addr.Kind == vsd.KindMaster {
		return vsd.MasterID(addr.Container)
	}
	if addr.Kind == vsd.KindPage {
		return vsd.PageID(addr.Container, addr.PageDup)
	}
	if addr.InMaster {
		return vsd.MasterID(addr.Container)
	}
	return vsd.PageID(addr.Container, addr.PageDup)
}

// pageParts is what finishUnits reads of one page: its objects by id,
// its props by id, and its hazards.
type pageParts struct {
	objects map[string]json.RawMessage
	// order is the object ids in read's paint order; parent maps an
	// object id to its group's id ("" at top level).
	order   []string
	parent  map[string]string
	props   map[string]json.RawMessage
	hazards []plan.Hazard
	// layers holds the page's layer addresses as read shows them.
	layers map[string]bool
	// noted holds each address read's notes name: an object read
	// left out is listed there.
	noted map[string]bool
}

// eachPage calls visit with each page of addrs read from the drawing data
// (readPageParts), which it opens once.
func eachPage(data []byte, base, units string, addrs []string, visit func(address string, page *pageParts, err error)) error {
	pages, err := read.OpenPages(data)
	if err != nil {
		return err
	}
	defer pages.Close()
	for _, address := range addrs {
		page, err := readPageParts(pages, base, address, units)
		visit(address, page, err)
	}
	return nil
}

// readPageParts reads one page of a drawing and returns its objects, props
// and hazards, keeping each object's raw bytes.
func readPageParts(pages *read.Pages, base, address, units string) (*pageParts, error) {
	b, err := pages.Page(base, address, read.Options{Units: units})
	if err != nil {
		return nil, err
	}
	var page pageForChanged
	if err := json.Unmarshal(b, &page); err != nil {
		return nil, err
	}
	out := &pageParts{objects: map[string]json.RawMessage{}, props: map[string]json.RawMessage{}, parent: map[string]string{}, layers: map[string]bool{}, noted: map[string]bool{}}
	for _, l := range page.Layers {
		out.layers[l.ID] = true
	}
	for _, n := range page.Notes {
		out.noted[n.At] = true
	}
	for _, raw := range page.Objects {
		var id objectID
		if err := json.Unmarshal(raw, &id); err != nil {
			continue
		}
		out.objects[id.ID] = raw
		out.order = append(out.order, id.ID)
		out.parent[id.ID] = id.Parent
		var withProps objectProps
		if err := json.Unmarshal(raw, &withProps); err != nil {
			continue
		}
		for _, praw := range withProps.Props {
			var pid objectID
			if err := json.Unmarshal(praw, &pid); err == nil {
				out.props[pid.ID] = praw
			}
		}
	}
	for _, raw := range page.Hazards {
		var h hazardJSON
		if err := json.Unmarshal(raw, &h); err != nil {
			continue
		}
		out.hazards = append(out.hazards, plan.Hazard{Kind: h.Kind, ID: h.ID, Detail: h.Detail})
	}
	return out, nil
}

// withDescendants returns changed with, after each changed group, every
// descendant of it whose read form differs between in and out (a box
// or move of a group carries its children; docs/contract.md §3, vsdx
// groups rule), in read's paint order, each listed once.
func withDescendants(changed []string, out, in map[string]*pageParts) []string {
	listed := make(map[string]bool, len(changed))
	for _, a := range changed {
		listed[a] = true
	}
	res := make([]string, 0, len(changed))
	members := map[string]*groupMembers{}
	for _, a := range changed {
		res = append(res, a)
		addr, err := vsd.Parse(a)
		if err != nil || addr.Kind != vsd.KindShape {
			continue
		}
		page := containerOf(addr)
		o, i := out[page], in[page]
		if o == nil || i == nil {
			continue
		}
		if members[page] == nil {
			members[page] = membersOf(o)
		}
		for _, id := range members[page].takeBelow(a) {
			if listed[id] {
				continue
			}
			if before, ok := i.objects[id]; ok && bytes.Equal(before, o.objects[id]) {
				continue
			}
			listed[id] = true
			res = append(res, id)
		}
	}
	return res
}

// groupMembers are the objects of a page and, by the group they are in,
// the places of a group's members in order, read's paint order. A group's
// members are taken out when they are walked, so walking every group of a
// page, however deep they nest, visits each object once.
type groupMembers struct {
	order []string
	of    map[string][]int
}

// membersOf returns the members of every group of page.
func membersOf(page *pageParts) *groupMembers {
	m := &groupMembers{order: page.order, of: map[string][]int{}}
	for i, id := range page.order {
		if group := page.parent[id]; group != "" {
			m.of[group] = append(m.of[group], i)
		}
	}
	return m
}

// takeBelow returns every descendant of group in read's paint order,
// except those an earlier call already gave.
func (m *groupMembers) takeBelow(group string) []string {
	found := m.take(group)
	for next := 0; next < len(found); next++ {
		found = append(found, m.take(m.order[found[next]])...)
	}
	slices.Sort(found)
	ids := make([]string, len(found))
	for i, at := range found {
		ids[i] = m.order[at]
	}
	return ids
}

// take returns the places of group's own members and forgets them.
func (m *groupMembers) take(group string) []int {
	found := m.of[group]
	delete(m.of, group)
	return found
}
