package integrity

import (
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// Scope is what a scoped check reads: the parts a plan changed, by part
// name. The package (content types, relationships), the workbook part,
// the styles and the shared strings' item count are always checked:
// they are small, and an added or removed part, a renamed sheet or an
// interned style is checked through them. A worksheet, a table or the
// calcChain is checked only when it is in Parts; a table in Parts puts
// its owning sheet in scope (a table is checked against its sheet's
// header cells).
type Scope struct {
	Parts []string
	// Copies maps a part the plan added as a copy (sheet.duplicate's new
	// worksheet) to the part it copied, by part name. A source that is
	// itself a copy is followed to the input part it came from. Only
	// GateScoped reads it: a copy's findings are budgeted by its
	// source's findings in the input (copyBudget).
	Copies map[string]string
}

// CheckScoped is Check restricted to s: the same findings
// Check makes, for the parts the scope reads; findings in a worksheet
// outside the scope are not made, and the sheet is not read. A part in
// Parts that the output no longer has (deleted) is skipped.
// TestGateMatchesFullCheck holds it to Check: on every fixture and
// corpus workbook, CheckScoped with every part in scope has exactly
// Check's findings, and for any scope its findings in the scoped parts
// are Check's in those parts.
func CheckScoped(data []byte, s Scope) *Findings {
	pkg, f, ok := openChecked(data)
	if !ok {
		return f
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	scope := map[string]bool{}
	for _, p := range s.Parts {
		scope[opc.PartKey(p)] = true
	}
	(&checker{f: f, pkg: pkg, scope: scope}).run()
	return f
}

// GateScoped is the commit gate of an xlsx plan: input and
// output are checked with the same scope, and an output with a finding
// the input lacks (Introduced) is refused with a *GateFailure. It
// returns the output's findings either way (the caller reports those on
// the changed parts as pre-existing hazards).
//
// A part in s.Copies is a copy of an input part: the copy may hold
// each finding its source held in the input, as often as the source
// held it (with the copy's part in place of the source's). Those are
// the input's defects carried into the copy, not the tool's (contract
// §10); more of them, or another kind, is introduced. The input check
// reads the sources too.
//
// The output is checked first; when it has no finding in the scope,
// nothing can be introduced and the input is not checked, so a clean
// output costs one check. (A narrower input scope, the parts with
// findings only, would not be sound: a table's duplicate-id and
// duplicate-name findings depend on which other tables the scope
// reads.) Cost: the scoped parts of the output, and of the input when
// the output has findings, streamed (worksheets and shared strings
// never as trees).
func GateScoped(input, output []byte, s Scope) (*Findings, error) {
	after := CheckScoped(output, s)
	if after.Empty() {
		return after, nil
	}
	sources := copySources(s.Copies)
	in := Scope{Parts: s.Parts}
	if len(sources) > 0 {
		in.Parts = append(append([]string(nil), s.Parts...), slices.Sorted(maps.Values(sources))...)
	}
	before := CheckScoped(input, in)
	err := GateFindings(copyBudget(before, after, sources), after)
	labelCopies(after, before, sources)
	return after, err
}

// labelCopies sets, for each copy in sources (copy part key to the key
// of the input part its markup came from), what after's findings in
// the copy say of their source (Finding.From): the address of the
// source's sheet as before's workbook lists it (sheet:Budget), or its
// part name, without the leading slash, when it lists none. A finding
// the copy carries is the input's, and the agent is told where it came
// from (rulings C17, C21).
func labelCopies(after, before *Findings, sources map[string]string) {
	for c, src := range sources {
		label := strings.TrimPrefix(src, "/")
		if name, ok := before.sheets[src]; ok {
			label = model.SheetID(name)
		}
		if after.from == nil {
			after.from = map[string]string{}
		}
		after.from[c] = label
	}
}

// copySources resolves copies (copy part to the part it copied) to
// part keys, each copy to the first source that is not itself a copy:
// the input part its markup came from. A copy on a cycle (never made by
// a plan) has no source and carries nothing.
func copySources(copies map[string]string) map[string]string {
	if len(copies) == 0 {
		return nil
	}
	keyed := make(map[string]string, len(copies))
	for c, src := range copies {
		keyed[opc.PartKey(c)] = opc.PartKey(src)
	}
	out := make(map[string]string, len(keyed))
	for c, src := range keyed {
		// At most len(keyed) steps: a longer walk has met a cycle.
		for range len(keyed) {
			next, ok := keyed[src]
			if !ok {
				break
			}
			src = next
		}
		if _, cyc := keyed[src]; !cyc {
			out[c] = src
		}
	}
	return out
}

// copyBudget returns before with, for each finding of after in a copy
// (sources: copy part key to source part key), the count before has of
// that finding in the copy's source: what the copy may hold without
// introducing anything. Before's own counts in the copy's part (a part
// the input held under the same name) are not added: the copy's markup
// is its source's.
func copyBudget(before, after *Findings, sources map[string]string) *Findings {
	if len(sources) == 0 {
		return before
	}
	byKey := map[Finding]int{}
	for k, n := range before.counts {
		k.Part = opc.PartKey(k.Part)
		byKey[k] += n
	}
	out := &Findings{counts: maps.Clone(before.counts), keys: maps.Clone(before.keys), totals: maps.Clone(before.totals)}
	if out.counts == nil {
		out.counts, out.keys, out.totals = map[Finding]int{}, map[[2]string]int{}, map[[2]string]int{}
	}
	keys, totals := byPartKey(before.keys), byPartKey(before.totals)
	for _, k := range after.Kinds() {
		src, ok := sources[opc.PartKey(k.Part)]
		if !ok {
			continue
		}
		out.counts[identity(k)] = byKey[Finding{Kind: k.Kind, Part: src, Key: k.Key}]
		kp, from := [2]string{string(k.Kind), k.Part}, [2]string{string(k.Kind), src}
		out.keys[kp], out.totals[kp] = keys[from], totals[from]
	}
	return out
}

// byPartKey returns counts, per kind and part, with each part by its key.
func byPartKey(counts map[[2]string]int) map[[2]string]int {
	out := make(map[[2]string]int, len(counts))
	for kp, n := range counts {
		out[[2]string{kp[0], opc.PartKey(kp[1])}] += n
	}
	return out
}
