package main

import (
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"regexp"
	"slices"
	"strings"
)

// state is what a document shows a reader, without what another way to the
// same result changes: new ids, revision numbers, dates and authors.
type state struct {
	view any
	// ids are the addresses of the objects there are.
	ids map[string]bool
}

// noise are the keys that never count.
var noise = map[string]bool{
	"base": true, "part": true, "parts": true, "notes": true, "date": true, "durable_id": true,
	"para_id": true, "projection_version": true, "id_repairs_needed": true, "ranges": true,
	"author": true, "paragraph_start": true, "paragraph_end": true, "other_styles": true,
	"created": true, "modified": true, "styles": true, "stories": true, "hazards": true, "values_stale": true, "ppt": true,
}

// reads are the commands that show all of a document but its pages.
var reads = map[string][][]string{
	"docx": {{"--view", "final", "--ids", "--layout"}, {"--view", "original", "--ids", "--layout"}, {"--kind", "comments"}, {"--kind", "bookmarks"}},
	"xlsx": {{}, {"--kind", "comments"}},
	"vsdx": {{}},
	"pptx": {{}},
}

// pages are the key that lists a document's pages, and how to read one.
var pages = map[string]struct {
	key  string
	args []string
}{
	"xlsx": {"sheets", []string{"--detail", "styles", "--sheet"}},
	"vsdx": {"pages", []string{"--page"}},
	"pptx": {"slides", []string{"--slide"}},
}

// state reads a document. Objects old does not have are new: they are known
// by what they show, not by their id.
func (b *bench) state(t task, file string, old *state) (*state, error) {
	format := t.format()
	s := &state{ids: map[string]bool{}}
	var views []any
	read := func(args ...string) (any, error) {
		data, err := b.call(append([]string{format, "read", file}, args...)...)
		if err != nil {
			return nil, err
		}
		var v any
		if err := json.Unmarshal(data, &v); err != nil {
			return nil, fmt.Errorf("read %s: %w", file, err)
		}
		return v, nil
	}
	for i, args := range reads[format] {
		v, err := read(args...)
		if err != nil {
			return nil, err
		}
		views = append(views, v)
		p := pages[format]
		if top, ok := v.(map[string]any); ok && i == 0 && p.key != "" {
			list, ok := top[p.key].([]any)
			if !ok {
				return nil, fmt.Errorf("read %s: no %s", file, p.key)
			}
			for _, page := range list {
				o, _ := page.(map[string]any) //nolint:errcheck // nothing has no id either
				id, ok := o["id"].(string)
				if !ok {
					id, ok = o["slide"].(string)
				}
				if !ok {
					return nil, fmt.Errorf("read %s: a page without an id", file)
				}
				v, err := read(append(slices.Clone(p.args), id)...)
				if err != nil {
					return nil, err
				}
				views = append(views, v)
			}
		}
	}
	s.collect(views)
	n := normaliser{task: t, names: map[string]string{}}
	if old != nil {
		n.name(views, old.ids)
	}
	s.view = n.clean(views)
	return s, nil
}

// objects calls f with each object of a page, in v at any depth.
func objects(v any, f func(o map[string]any)) {
	switch v := v.(type) {
	case []any:
		for _, x := range v {
			objects(x, f)
		}
	case map[string]any:
		if list, ok := v["objects"].([]any); ok {
			for _, x := range list {
				if o, ok := x.(map[string]any); ok {
					f(o)
				}
			}
		}
	}
}

// collect gathers the ids of the objects.
func (s *state) collect(views []any) {
	objects(views, func(o map[string]any) {
		if id, ok := o["id"].(string); ok {
			s.ids[id] = true
		}
	})
}

// normaliser drops from a read what does not count for a task.
type normaliser struct {
	task task
	// names replaces the ids of new objects, "s12", by what they show.
	names map[string]string
}

// tags are the marks of an HTML text.
var tags = regexp.MustCompile(`<[^>]*>`)

// name names the objects that are not in old by their text or their glue.
func (n *normaliser) name(views []any, old map[string]bool) {
	fresh := func(o map[string]any) (string, bool) {
		id, ok := o["id"].(string)
		_, short, _ := strings.Cut(id, "/")
		return short, ok && !old[id]
	}
	objects(views, func(o map[string]any) {
		if id, ok := fresh(o); ok && o["kind"] != "connector" {
			html, _ := o["html"].(string) //nolint:errcheck // absent text is no text
			n.names[id] = "new:" + tags.ReplaceAllString(html, "")
		}
	})
	objects(views, func(o map[string]any) {
		if id, ok := fresh(o); ok && o["kind"] == "connector" {
			n.names[id] = fmt.Sprintf("new:%v-%v", n.glue(o["from_glue"]), n.glue(o["to_glue"]))
		}
	})
}

// glue replaces a new object's id in "s12:3".
func (n *normaliser) glue(v any) any {
	s, ok := v.(string)
	if !ok {
		return v
	}
	id, point, found := strings.Cut(s, ":")
	if name, ok := n.names[id]; ok {
		id = name
	}
	if found {
		id += ":" + point
	}
	return id
}

// ids are the attributes of docx markup that name a thing or number it, and
// the marks a comment's place leaves.
var ids = regexp.MustCompile(`<span data-comment-[^>]*></span>| (id|data-list|data-revision|data-author|data-date)="[^"]*"`)

// clean returns v without what does not count.
func (n *normaliser) clean(v any) any {
	switch v := v.(type) {
	case []any:
		out := make([]any, len(v))
		for i, x := range v {
			out[i] = n.clean(x)
		}
		return out
	case map[string]any:
		out := map[string]any{}
		id, _ := v["id"].(string) //nolint:errcheck // most objects have none
		_, short, _ := strings.Cut(id, "/")
		name, fresh := n.names[short]
		for _, k := range slices.Sorted(maps.Keys(v)) {
			switch {
			case noise[k] && !(k == "styles" && n.task.format() == "xlsx"), fresh && slices.Contains(n.task.Free, k), k == "print_orientation" && slices.Contains(n.task.Free, k):
			case k == "id" && fresh:
				out[k] = name
			case k == "from_glue" || k == "to_glue" || k == "connector":
				out[k] = n.glue(v[k])
			case k == "markup":
				out[k] = ids.ReplaceAllString(fmt.Sprint(v[k]), "")
			case k == "connections" || k == "colors" || k == "fonts":
			case k == "f":
				out[k] = n.formula(fmt.Sprint(v[k]))
			case k == "objects":
				list, _ := n.clean(v[k]).([]any) //nolint:errcheck // a list stays one
				slices.SortStableFunc(list, byID)
				out[k] = list
			case n.task.format() == "xlsx" && k == "v" && v["f"] != nil:
			default:
				out[k] = n.clean(n.open(k, v[k]))
			}
		}
		return out
	}
	return v
}

// open returns the list called name without its members' fields that the
// prompt leaves open. An error alert that only warns is never open: it lets
// the entry pass.
func (n *normaliser) open(name string, v any) any {
	list, ok := v.([]any)
	if !ok {
		return v
	}
	out := slices.Clone(list)
	for i, x := range list {
		o, ok := x.(map[string]any)
		if !ok {
			continue
		}
		o = maps.Clone(o)
		maps.DeleteFunc(o, func(k string, v any) bool {
			alert, _ := v.(map[string]any) //nolint:errcheck // most fields are none
			style := alert["style"]
			return slices.Contains(n.task.Free, name+"."+k) && (style == nil || style == "stop")
		})
		out[i] = o
	}
	return out
}

// byID orders objects by id; their order on the page counts through z only
// for those there were.
func byID(a, b any) int { return strings.Compare(idOf(a), idOf(b)) }

// idOf returns an object's id.
func idOf(v any) string {
	m, ok := v.(map[string]any)
	if !ok {
		return ""
	}
	return fmt.Sprint(m["id"])
}

// formula returns the task's own form of a formula that is as good.
func (n *normaliser) formula(f string) string {
	for _, r := range []string{"2", "3", "4"} {
		for _, same := range n.task.Same {
			if strings.ReplaceAll(f, " ", "") == strings.ReplaceAll(same, "#", r) {
				return strings.ReplaceAll(n.task.As, "#", r)
			}
		}
	}
	return f
}

// near is how far apart two coordinates may be, in points.
const near = 0.6

// diff returns how got differs from want, at most ten differences.
func diff(at string, want, got any) []string {
	var out []string
	switch w := want.(type) {
	case []any:
		g, ok := got.([]any)
		if !ok || len(g) != len(w) {
			return []string{fmt.Sprintf("%s: want %s, got %s", at, short(want), short(got))}
		}
		for i := range w {
			out = append(out, diff(fmt.Sprintf("%s[%d]", at, i), w[i], g[i])...)
		}
	case map[string]any:
		g, ok := got.(map[string]any)
		if !ok {
			return []string{fmt.Sprintf("%s: want %s, got %s", at, short(want), short(got))}
		}
		keys := maps.Clone(w)
		maps.Copy(keys, g)
		for _, k := range slices.Sorted(maps.Keys(keys)) {
			out = append(out, diff(at+"."+k, w[k], g[k])...)
		}
	case float64:
		g, ok := got.(float64)
		place := regexp.MustCompile(`\.(box|from|to|pin|elbows)(\[\d+\])+$`).MatchString(at)
		if !ok || w != g && (!place || math.Abs(w-g) > near) {
			return []string{fmt.Sprintf("%s: want %v, got %s", at, w, short(got))}
		}
	default:
		if want != got {
			return []string{fmt.Sprintf("%s: want %s, got %s", at, short(want), short(got))}
		}
	}
	return out[:min(len(out), 10)]
}

// short prints a value, cut to a line.
func short(v any) string {
	data, err := json.Marshal(v)
	if err != nil {
		return err.Error()
	}
	if len(data) > 300 {
		return string(data[:300]) + "..."
	}
	return string(data)
}
