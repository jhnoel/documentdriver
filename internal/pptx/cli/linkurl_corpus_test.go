package pptxcli

import (
	"bytes"
	"encoding/json"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/linkurl"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestLinkTargetsCorpus: on every corpus deck with an external
// hyperlink on a slide or notes slide, every text body and every
// slide's notes whose HTML read shows with a link is sent back as read
// shows it, in one plan (text.set, slide.set_speaker_notes): it is accepted
// whatever the stored targets are (rulings R4) and writes nothing. It
// logs the stored hyperlink targets by class under rulings F3.
func TestLinkTargetsCorpus(t *testing.T) {
	paths := testdeck.Corpus(t)
	files := corpustest.Files(paths, os.Getenv("PPTX_CORPUS"))
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		if !hasExternalLinks(f.Path, *r) {
			return
		}
		(*r)["decks with links"]++
		var out, errb bytes.Buffer
		if run([]string{"read", f.Path}, &out, &errb) != 0 {
			(*r)["deck read refused"]++
			return
		}
		var list struct {
			Slides []struct {
				Slide string `json:"slide"`
				Notes string `json:"speaker_notes"`
			} `json:"slides"`
		}
		if err := json.Unmarshal(out.Bytes(), &list); err != nil {
			t.Fatal(err)
		}
		var ops []string
		for _, s := range list.Slides {
			if strings.Contains(s.Notes, "href=") {
				ops = append(ops, `{"op":"slide.set_speaker_notes","at":"`+s.Slide+`","html":`+marshal(t, s.Notes)+`}`)
			}
			out.Reset()
			errb.Reset()
			if run([]string{"read", f.Path, "--slide", s.Slide}, &out, &errb) != 0 {
				(*r)["slide read refused"]++
				continue
			}
			var v any
			if err := json.Unmarshal(out.Bytes(), &v); err != nil {
				t.Fatal(err)
			}
			for _, o := range linkedBodies(v) {
				ops = append(ops, `{"op":"text.set","at":"`+o[0]+`","html":`+marshal(t, o[1])+`}`)
			}
		}
		if len(ops) == 0 {
			return
		}
		(*r)["bodies sent back"] += len(ops)
		plan := filepath.Join(t.TempDir(), "plan.json")
		if err := os.WriteFile(plan, []byte(`{"ops":[`+strings.Join(ops, ",")+`]}`), 0o600); err != nil {
			t.Fatal(err)
		}
		out.Reset()
		errb.Reset()
		if code := run([]string{"apply", f.Path, plan, "--dry-run"}, &out, &errb); code != 0 {
			var v struct {
				Errors []cli.Error `json:"errors"`
			}
			if err := json.Unmarshal(errb.Bytes(), &v); err == nil && len(v.Errors) > 0 {
				e := v.Errors[0]
				if e.Code == cli.CodeInvalidOperation && strings.Contains(e.Message, "a new link target") {
					t.Errorf("send-back refused a stored link: %s %s", e.Path, e.Message)
					(*r)["link refusals"]++
					return
				}
				(*r)["send-back refused for another reason: "+e.Code]++
				return
			}
			t.Errorf("apply: exit %d %s", code, errb.String())
			return
		}
		var got struct {
			Parts []string `json:"parts"`
		}
		if err := json.Unmarshal(out.Bytes(), &got); err != nil {
			t.Fatal(err)
		}
		if len(got.Parts) == 0 {
			(*r)["send-back plans writing nothing"]++
		} else {
			(*r)["send-back plans writing parts (not a link fault)"]++
		}
	})
	total := map[string]int{}
	for _, r := range res {
		for k, n := range r.Value {
			total[k] += n
		}
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%-60s %d", k, total[k])
	}
}

// hasExternalLinks reports whether a slide or notes slide of the deck at
// path has an external hyperlink relationship, counting each one's
// target by class in r.
func hasExternalLinks(path string, r map[string]int) bool {
	p, err := opc.Open(path)
	if err != nil {
		return false
	}
	defer p.Close() //nolint:errcheck // read-only
	found := false
	for _, name := range p.Names() {
		if !strings.HasPrefix(name, "/ppt/slides/") && !strings.HasPrefix(name, "/ppt/notesSlides/") || strings.Contains(name, "_rels") {
			continue
		}
		rels, err := p.Rels(name)
		if err != nil {
			continue
		}
		for _, rel := range rels.All() {
			if ctypes.Is(rel.Type, ctypes.RelHyperlink) && rel.External() {
				found = true
				r["stored target: "+targetClass(rel.Target)]++
			}
		}
	}
	return found
}

// targetClass is a stored target's class under rulings F3: allowed,
// another scheme (named) or no scheme.
func targetClass(u string) string {
	if linkurl.Allowed(u) {
		return "allowed"
	}
	if s, ok := linkurl.Scheme(strings.Trim(u, " ")); ok {
		return "other scheme " + ascii.Lower(s)
	}
	return "no scheme"
}

// linkedBodies returns the id and html of every object in a slide view
// whose html holds a link.
func linkedBodies(v any) [][2]string {
	var out [][2]string
	var walk func(any)
	walk = func(v any) {
		switch x := v.(type) {
		case map[string]any:
			id, _ := x["id"].(string)
			h, _ := x["html"].(string)
			if id != "" && strings.Contains(h, "href=") {
				out = append(out, [2]string{id, h})
			}
			for _, k := range slices.Sorted(maps.Keys(x)) {
				walk(x[k])
			}
		case []any:
			for _, e := range x {
				walk(e)
			}
		}
	}
	walk(v)
	return out
}

// marshal is s as JSON text.
func marshal(t *testing.T, s string) string {
	t.Helper()
	b, err := cli.Marshal(s)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}
