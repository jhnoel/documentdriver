package apply

import (
	"fmt"
	"maps"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/docx/view"
)

// The result is a function of the input and the output (rulings R1, R3,
// B15): changed is every paragraph whose read differs (or that is new),
// and every table, section and comment thread whose read entry differs;
// deleted is every paragraph and comment address of the input that no
// longer resolves. A paragraph read shows is judged by its element in
// read's markup (with the list item and list that hold it, which carry
// its label); one read does not show (in a text box) by its bytes, and
// is listed as {"id"} alone. The helpers below derive both sets from
// read alone and compare them with what ChangedUnits reports.

// docUnits is what read shows of one document, for the result check.
type docUnits struct {
	// paras is each addressed paragraph's read: "shown " and its element
	// in the markup for one read shows, "hidden " and its bytes (paraIds
	// left out) for one it does not, by address, with order their order.
	paras map[string]string
	order []string
	// units are read's tables, sections and comments (read.Units), each
	// entry encoded, by address.
	units map[string]string
	// comments are the comment addresses.
	comments map[string]bool
	// body are the body paragraphs read shows, with their text, in order
	// (read's selections), for choosing plan targets.
	body [][2]string
	// tables, sections are the table and section addresses read lists.
	tables, sections []string
	// markup is read's markup of the document, and aliases the short
	// image src read writes in it (assets/iN) for each canonical asset
	// URL (read's assets: asset_url to url).
	markup  string
	aliases map[string]string
}

// reTag matches one tag of read's markup: its closing slash, name and
// attributes (quoted values may hold '>').
var reTag = regexp.MustCompile(`<(/?)([A-Za-z][A-Za-z0-9-]*)((?:[^>"']|"[^"]*"|'[^']*')*)>`)

// reIDAttr finds an id attribute in a tag's attribute text.
var reIDAttr = regexp.MustCompile(`(?:^|\s)id="([^"]*)"`)

// reParaID matches a stored paragraph id attribute in paragraph bytes.
var reParaID = regexp.MustCompile(`\s[A-Za-z0-9]+:paraId="[^"]*"`)

// shownParagraphs returns each element of markup that has an id, as
// read shows it, prefixed by the start tags of the list item it is the
// first element of and of that item's list.
func shownParagraphs(markup string) map[string]string {
	type open struct {
		name, tag, id string
		start         int
		children      int
	}
	out := map[string]string{}
	var stack []open
	for _, m := range reTag.FindAllStringSubmatchIndex(markup, -1) {
		closing := m[3] > m[2]
		name := markup[m[4]:m[5]]
		attrs := markup[m[6]:m[7]]
		if closing {
			for k := len(stack) - 1; k >= 0; k-- {
				if stack[k].name != name {
					continue
				}
				if e := stack[k]; e.id != "" {
					if _, seen := out[e.id]; !seen {
						ctx := ""
						if k >= 2 && stack[k-1].name == "li" && stack[k-1].children == 1 {
							ctx = stack[k-2].tag + stack[k-1].tag
						}
						out[e.id] = ctx + markup[e.start:m[1]]
					}
				}
				stack = stack[:k]
				break
			}
			continue
		}
		if len(stack) > 0 {
			stack[len(stack)-1].children++
		}
		if strings.HasSuffix(attrs, "/") {
			continue
		}
		o := open{name: name, tag: markup[m[0]:m[1]], start: m[0]}
		if id := reIDAttr.FindStringSubmatch(attrs); id != nil {
			o.id = id[1]
		}
		stack = append(stack, o)
	}
	return out
}

// reAttr finds one attribute's value in a tag's attribute text.
func reAttr(attrs, name string) (string, bool) {
	m := regexp.MustCompile(`(?:^|\s)` + regexp.QuoteMeta(name) + `="([^"]*)"`).FindStringSubmatch(attrs)
	if m == nil {
		return "", false
	}
	return m[1], true
}

// nearestReads derives from read's markup what ruling B38 lists under
// the nearest enclosing address: for each paragraph with an id, the
// bodies (outside their paragraphs with an id) of the notes it
// references, in order; for each section number, its headers' and
// footers' markup outside their paragraphs with an id, with the bodies
// of the notes referenced there. A paragraph with an id inside a body
// or story is replaced by its id: it is judged under its own address.
func nearestReads(markup string) (notesOf map[string]string, stories map[int]string) {
	type span struct {
		start, end int
		id         string
	}
	type open struct {
		name, id string
		start    int
		// cut are the spans of the paragraphs with an id inside it.
		cut  []span
		refs []string
	}
	without := func(o open, end int) string {
		var b strings.Builder
		from := o.start
		for _, c := range o.cut {
			if c.start >= from {
				b.WriteString(markup[from:c.start])
				b.WriteString("[" + c.id + "]")
				from = c.end
			}
		}
		b.WriteString(markup[from:end])
		return b.String()
	}
	bodies := map[string]string{}
	paraRefs := map[string][]string{}
	storyText, storyRefs := map[int]string{}, map[int][]string{}
	section := 0
	var stack []open
	for _, m := range reTag.FindAllStringSubmatchIndex(markup, -1) {
		closing := m[3] > m[2]
		name := markup[m[4]:m[5]]
		attrs := markup[m[6]:m[7]]
		if !closing {
			if name == "section" {
				section, _ = strconv.Atoi(func() string { v, _ := reAttr(attrs, "data-section"); return v }())
			}
			if name == "sup" {
				kind, ok1 := reAttr(attrs, "data-note")
				id, ok2 := reAttr(attrs, "data-note-id")
				if ok1 && ok2 {
					for k := len(stack) - 1; k >= 0; k-- {
						if (stack[k].id != "" && stack[k].name != "div") || stack[k].name == "header" || stack[k].name == "footer" {
							stack[k].refs = append(stack[k].refs, kind+" "+id)
							break
						}
					}
				}
			}
			if strings.HasSuffix(attrs, "/") {
				continue
			}
			o := open{name: name, start: m[0]}
			if id := reIDAttr.FindStringSubmatch(attrs); id != nil {
				o.id = id[1]
			}
			if name == "div" {
				kind, ok1 := reAttr(attrs, "data-note-body")
				id, ok2 := reAttr(attrs, "data-note-id")
				if ok1 && ok2 {
					o.id = kind + " " + id
				}
			}
			stack = append(stack, o)
			continue
		}
		for k := len(stack) - 1; k >= 0; k-- {
			if stack[k].name != name {
				continue
			}
			e := stack[k]
			switch {
			case name == "div" && e.id != "":
				if _, seen := bodies[e.id]; !seen {
					bodies[e.id] = without(e, m[1])
				}
			case name == "header" || name == "footer":
				storyText[section] += without(e, m[1])
				storyRefs[section] = append(storyRefs[section], e.refs...)
			case e.id != "":
				if _, seen := paraRefs[e.id]; !seen {
					paraRefs[e.id] = e.refs
				}
				for j := range k {
					stack[j].cut = append(stack[j].cut, span{e.start, m[1], e.id})
				}
			}
			stack = stack[:k]
			break
		}
	}
	notesOf, stories = map[string]string{}, map[int]string{}
	for id, refs := range paraRefs {
		for _, r := range refs {
			notesOf[id] += "\x00" + r + "\x00" + bodies[r]
		}
	}
	for n, text := range storyText {
		for _, r := range storyRefs[n] {
			text += "\x00" + r + "\x00" + bodies[r]
		}
		stories[n] = text
	}
	return notesOf, stories
}

// readDocUnits reads the document b as read shows it.
func readDocUnits(t *testing.T, b []byte) docUnits {
	t.Helper()
	r, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatalf("read: %v", err)
	}
	v := r.Value
	markup, _ := v["markup"].(string)
	shown := shownParagraphs(markup)
	notesOf, stories := nearestReads(markup)
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	u := docUnits{paras: map[string]string{}, units: map[string]string{}, comments: map[string]bool{}, markup: markup, aliases: map[string]string{}}
	assets, _ := v["assets"].([]any)
	for _, a := range assets {
		if o, ok := a.(read.Object); ok {
			url, ok1 := o["url"].(string)
			canonical, ok2 := o["asset_url"].(string)
			if ok1 && ok2 {
				u.aliases[canonical] = url
			}
		}
	}
	add := func(id string, bytes string) {
		if _, seen := u.paras[id]; seen {
			return
		}
		u.order = append(u.order, id)
		if el, ok := shown[id]; ok {
			u.paras[id] = "shown " + el + notesOf[id]
		} else {
			u.paras[id] = "hidden " + reParaID.ReplaceAllString(bytes, "")
		}
	}
	ids := d.ParaIDs().IDs
	for _, p := range d.XML.AllParagraphs() {
		if id, ok := ids[p]; ok {
			add(id.ID, string(p.Bytes()))
		}
	}
	for _, p := range view.StoryParagraphs(d) {
		if !p.Comment {
			add(p.ID, string(p.Node.Bytes()))
		}
	}
	units := read.Units(d)
	for _, kind := range []string{"tables", "sections", "comments"} {
		list, _ := units[kind].([]any)
		for _, e := range list {
			o := e.(read.Object)
			id, _ := o["id"].(string)
			s, err := read.Encode(o, false)
			if err != nil {
				t.Fatal(err)
			}
			if kind == "sections" {
				if i, ok := o["index"].(int); ok {
					s += "\x00stories " + stories[i]
				}
			}
			u.units[id] = s
			switch kind {
			case "comments":
				u.comments[id] = true
			case "tables":
				u.tables = append(u.tables, id)
			case "sections":
				u.sections = append(u.sections, id)
			}
		}
	}
	if sel, ok := v["selections"].(read.Object); ok {
		list, _ := sel["paragraphs"].([]any)
		for _, e := range list {
			pair, ok := e.([]any)
			if !ok || len(pair) != 2 {
				continue
			}
			id, _ := pair[0].(string)
			text, _ := pair[1].(string)
			if strings.HasPrefix(u.paras[id], "shown ") {
				u.body = append(u.body, [2]string{id, text})
			}
		}
	}
	return u
}

// resultMismatches compares the result of a plan with what read shows of
// its input in and output out and returns each disagreement: a unit read
// shows differently (or a new one) that changed leaves out or the
// reverse, an entry in the wrong shape ({id, html} for a paragraph read
// shows, {id} alone for one it does not), and a paragraph or comment
// address of the input that stopped resolving that deleted leaves out or
// the reverse, changed markup other than view.AffectedMarkup's, and an
// entry whose html is not what read of its address shows in the output
// (readOfAddress; ruling B43).
// before are the input's units as the CLI takes them
// (Options.Input). hidden counts the changed paragraphs read does not
// show, gone the deleted ones.
func resultMismatches(t *testing.T, in, out []byte, before read.Object, res *Result) (bad []string, hidden, gone int) {
	t.Helper()
	pre, post := readDocUnits(t, in), readDocUnits(t, out)
	want := map[string]bool{}
	for _, id := range post.order {
		if pre.paras[id] != post.paras[id] {
			want[id] = true
		}
	}
	for id, s := range post.units {
		if pre.units[id] != s {
			want[id] = true
		}
	}
	lost := map[string]bool{}
	for _, id := range pre.order {
		if _, ok := post.paras[id]; !ok {
			lost[id] = true
		}
	}
	for id := range pre.comments {
		if !post.comments[id] {
			lost[id] = true
		}
	}
	if res.Output != nil {
		// The markup of changed paragraphs is the filtered render's, the
		// reference view.AffectedMarkup is tested against.
		wantMarkup, err := view.AffectedMarkup(res.Output, res.Changed, viewOpt)
		if err != nil {
			t.Fatal(err)
		}
		if !maps.Equal(wantMarkup, res.Markup) {
			bad = append(bad, "changed markup differs from view.AffectedMarkup's")
		}
	}
	ids, deleted := ChangedUnits(before, res, true)
	full, _ := ChangedUnits(before, res, false)
	if len(full) != len(ids) {
		return []string{fmt.Sprintf("--changed full has %d entries, --changed ids %d", len(full), len(ids))}, 0, 0
	}
	got := map[string]bool{}
	for i, c := range ids {
		id, _ := c.(string)
		if got[id] {
			bad = append(bad, "changed twice: "+id)
		}
		got[id] = true
		if !want[id] {
			bad = append(bad, "changed lists "+id+", which read shows the same")
		}
		e, _ := full[i].(read.Object)
		if e["id"] != id {
			bad = append(bad, fmt.Sprintf("changed --changed full entry %d is %v, --changed ids %s", i, e, id))
			continue
		}
		if p, ok := post.paras[id]; ok {
			if strings.HasPrefix(p, "hidden ") {
				hidden++
			}
			_, html := e["html"]
			if shown := strings.HasPrefix(p, "shown "); html != shown || len(e) != map[bool]int{true: 2, false: 1}[shown] {
				bad = append(bad, fmt.Sprintf("changed entry of %s (shown %v): %v", id, shown, slices.Sorted(maps.Keys(e))))
			}
		}
		if html, ok := e["html"].(string); ok {
			// The one exception: changed names an image by its canonical
			// asset URL where read writes its alias (assets/iN), two
			// derivations of one fact that ruling B41 (T38 chunk 2) makes
			// one; read's own alias map is applied first, so every other
			// byte is judged.
			if why := readOfAddress(post.markup, id, view.AliasSources(html, post.aliases)); why != "" {
				bad = append(bad, why)
			}
		}
	}
	for _, id := range slices.Sorted(maps.Keys(want)) {
		if !got[id] {
			bad = append(bad, "changed leaves out "+id+", which read shows differently")
		}
	}
	listed := map[string]bool{}
	for _, id := range deleted {
		if strings.Contains(id, "/") {
			continue // an equation or placeholder a delete field named
		}
		listed[id] = true
		if strings.HasPrefix(pre.paras[id], "hidden ") {
			gone++
		}
		if !lost[id] {
			bad = append(bad, "deleted lists "+id+", which still resolves")
		}
	}
	for _, id := range slices.Sorted(maps.Keys(lost)) {
		if !listed[id] {
			bad = append(bad, "deleted leaves out "+id+", which no longer resolves")
		}
	}
	return bad, hidden, gone
}

// checkResult reviews plan text on path (nothing is written) and returns
// the result's mismatches with read and its counts (resultMismatches),
// or the refusal's code and path when the plan was refused, and whether
// the narrowed comparison judged it (runText checks it against the full
// one).
func checkResult(t *testing.T, path string, text []byte) (bad []string, hidden, gone int, refused string, narrowed bool) {
	t.Helper()
	in, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	var before read.Object
	res, err := runText(path, text, Options{View: viewOpt, Input: func(d *model.Document) { before = read.Units(d) }})
	if err != nil {
		t.Fatal(err)
	}
	if res.Outcome == Rejected {
		return nil, 0, 0, res.Diagnostic.Code + " " + res.Diagnostic.Path, false
	}
	out := res.Snapshot
	if out == nil {
		out = in
	}
	bad, hidden, gone = resultMismatches(t, in, out, before, res)
	return bad, hidden, gone, "", res.narrowed
}

// sweepPlans are the plans the corpus sweep runs on a document, by name
// (one or more operations each), from what read shows of it: body
// paragraphs with their text, tables, sections and comments.
func sweepPlans(u docUnits) map[string]string {
	plans := map[string]string{
		"header.set":                     `[{"op":"header.set","at":"section:1","html":"<p>Sweep header.</p>"}]`,
		"section.set_margins":            `[{"op":"section.set_margins","top":50}]`,
		"revision.accept":                `[{"op":"revision.accept","all":true}]`,
		"revision.reject":                `[{"op":"revision.reject","all":true}]`,
		"revision.convert_to_formatting": `[{"op":"revision.convert_to_formatting","all":true}]`,
	}
	if len(u.body) > 0 {
		first, mid := u.body[0], u.body[len(u.body)/2]
		for _, p := range u.body {
			if strings.TrimSpace(p[1]) != "" {
				first = p
				break
			}
		}
		plans["paragraph.insert"] = `[{"op":"paragraph.insert","at":"` + mid[0] + `","position":"after","html":"<p>Sweep inserted.</p>"}]`
		plans["paragraph.insert before"] = `[{"op":"paragraph.insert","at":"` + first[0] + `","position":"before","html":"<p>Sweep inserted.</p>"}]`
		plans["paragraph.replace"] = `[{"op":"paragraph.replace","at":"` + mid[0] + `","html":"<p>Sweep replaced.</p>"}]`
		plans["paragraph.delete"] = `[{"op":"paragraph.delete","at":"` + mid[0] + `"}]`
		plans["paragraph.format"] = `[{"op":"paragraph.format","at":"` + mid[0] + `","alignment":"center"}]`
		plans["list.set"] = `[{"op":"list.set","at":["` + first[0] + `"],"format":"decimal"}]`
		plans["comment.add"] = `[{"op":"comment.add","at":"` + first[0] + `","text":"Sweep comment."}]`
		plans["section.set_boundary"] = `[{"op":"section.set_boundary","at":"` + mid[0] + `","break_type":"nextPage"}]`
		// A paragraph between two list items: taking it out joins two
		// lists, which changes the read of the items after it (the
		// narrowed comparison's neighbour rule).
		item := func(i int) bool { return strings.Contains(u.paras[u.body[i][0]], "<li") }
		for i := 1; i+1 < len(u.body); i++ {
			if item(i-1) && !item(i) && item(i+1) {
				plans["paragraph.delete between lists"] = `[{"op":"paragraph.delete","at":"` + u.body[i][0] + `"}]`
				break
			}
		}
		// A paragraph put between two list items splits the list, which
		// changes the read of the items after it.
		for i := 0; i+1 < len(u.body); i++ {
			if item(i) && item(i+1) {
				plans["paragraph.insert in a list"] = `[{"op":"paragraph.insert","at":"` + u.body[i][0] + `","position":"after","html":"<p>Sweep inserted.</p>"}]`
				break
			}
		}
		for _, p := range u.body {
			if strings.Contains(u.paras[p[0]], "<opaque") {
				plans["paragraph.delete placeholder"] = `[{"op":"paragraph.delete","at":"` + p[0] + `"}]`
				break
			}
		}
		if word := strings.Fields(first[1]); len(word) > 0 && strings.Contains(first[1], word[0]) {
			plans["text.replace"] = `[{"op":"text.replace","at":"` + first[0] + `","select":` + quoteJSON(word[0]) + `,"with":"Sweep"}]`
		}
	}
	if len(u.tables) > 0 {
		tb := u.tables[0]
		plans["row.insert"] = `[{"op":"row.insert","at":"` + tb + `/row:1","position":"after","count":1}]`
		plans["row.delete"] = `[{"op":"row.delete","at":"` + tb + `/row:1","count":1}]`
		plans["table.delete"] = `[{"op":"table.delete","at":"` + tb + `"}]`
		plans["cell.format"] = `[{"op":"cell.format","at":"` + tb + `/row:1/cell:1","format":{"fill":"#FF0000"}}]`
	}
	for id := range u.comments {
		plans["comment.delete"] = `[{"op":"comment.delete","at":"` + id + `"}]`
		break
	}
	if len(u.sections) > 1 {
		plans["section.set_layout"] = `[{"op":"section.set_layout","at":"` + u.sections[1] + `","orientation":"landscape"}]`
	}
	return plans
}

// quoteJSON is s as a JSON string.
func quoteJSON(s string) string {
	e, err := read.Encode(s, false)
	if err != nil {
		return `""` // a plan with an empty select is refused, and counted
	}
	return e
}
