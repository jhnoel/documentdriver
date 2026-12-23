package opc

import (
	"slices"
	"strings"
	"testing"
)

// reachPackage builds a package whose relationships form a small graph:
// the package reaches a, a reaches b and c (and itself, and an external
// target), b reaches c and a missing part, and d is reached by nothing.
// A malformed relationships part hangs off c when broken is set.
func reachPackage(t *testing.T, broken bool) *Package {
	t.Helper()
	rel := func(id, target, mode string) string {
		if mode != "" {
			mode = ` TargetMode="` + mode + `"`
		}
		return `<Relationship Id="` + id + `" Type="urn:t" Target="` + target + `"` + mode + `/>`
	}
	rels := func(rs ...string) string {
		return `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` + strings.Join(rs, "") + `</Relationships>`
	}
	ms := []ZipMember{
		{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/></Types>`},
		{Name: "_rels/.rels", Body: rels(rel("r1", "x/a.xml", ""))},
		{Name: "x/a.xml", Body: `<a/>`},
		{Name: "x/_rels/a.xml.rels", Body: rels(rel("r1", "b.xml", ""), rel("r2", "/x/c.xml", ""), rel("r3", "a.xml", ""), rel("r4", "http://example.com/", "External"))},
		{Name: "x/b.xml", Body: `<b/>`},
		{Name: "x/_rels/b.xml.rels", Body: rels(rel("r1", "c.xml", ""), rel("r2", "gone.xml", ""))},
		{Name: "x/c.xml", Body: `<c/>`},
		{Name: "x/d.xml", Body: `<d/>`},
	}
	if broken {
		ms = append(ms, ZipMember{Name: "x/_rels/c.xml.rels", Body: `<Relationships`})
	}
	b, err := BuildZip(ms...)
	if err != nil {
		t.Fatal(err)
	}
	p, err := OpenBytes(b, Limits{})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { p.Close() })
	return p
}

// keys returns the sorted part names of a Reach result.
func keys(m map[string]string) string {
	var out []string
	for _, v := range m {
		out = append(out, v)
	}
	slices.Sort(out)
	return strings.Join(out, " ")
}

// TestReach: the parts reached from the package and from a part, a
// skipped part neither returned nor walked, every relationship visited
// once with its source, and an unreadable relationships part reported.
func TestReach(t *testing.T) {
	p := reachPackage(t, false)
	got, ok := p.Reach("/", nil, nil)
	if !ok || keys(got) != "/x/a.xml /x/b.xml /x/c.xml" {
		t.Errorf("from the package: %s (complete %v)", keys(got), ok)
	}
	got, ok = p.Reach("/x/b.xml", nil, nil)
	if !ok || keys(got) != "/x/b.xml /x/c.xml" {
		t.Errorf("from b: %s (complete %v)", keys(got), ok)
	}
	var seen []string
	got, _ = p.Reach("/", func(name string) bool { return PartKey(name) == PartKey("/x/B.xml") }, func(src string, _ Relationship, target string) {
		seen = append(seen, src+">"+target)
	})
	// c is still reached from a directly; b's own relationship to c is
	// not walked, so it is not visited.
	if keys(got) != "/x/a.xml /x/c.xml" {
		t.Errorf("skipping b: %s", keys(got))
	}
	if s := strings.Join(seen, " "); s != "/>/x/a.xml /x/a.xml>/x/b.xml /x/a.xml>/x/c.xml /x/a.xml>/x/a.xml" {
		t.Errorf("visited %s", s)
	}
	if got, ok := p.Reach("/x/none.xml", nil, nil); !ok || len(got) != 0 {
		t.Errorf("from a missing part: %v %v", got, ok)
	}
	if _, ok := reachPackage(t, true).Reach("/", nil, nil); ok {
		t.Error("an unreadable relationships part was not reported")
	}
}

// TestOnlyFrom: a part goes with the parts it refers to that nothing else
// refers to, a cycle with it; a part another part refers to stays, one the
// package does not reach included; and an unreadable relationships part
// keeps everything.
func TestOnlyFrom(t *testing.T) {
	p := reachPackage(t, false)
	for _, c := range []struct{ start, want string }{
		{"/x/b.xml", ""},
		{"/x/d.xml", "/x/d.xml"},
		{"/x/none.xml", ""},
	} {
		if got := strings.Join(p.OnlyFrom([]string{c.start}), " "); got != c.want {
			t.Errorf("from %s: %q, want %q", c.start, got, c.want)
		}
	}
	rels, err := p.Rels("/")
	if err != nil {
		t.Fatal(err)
	}
	rels.Remove("r1")
	if got := strings.Join(p.OnlyFrom([]string{"/x/a.xml"}), " "); got != "/x/a.xml /x/b.xml /x/c.xml" {
		t.Errorf("a on its own: %q", got)
	}
	d, err := p.Rels("/x/d.xml")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := d.Add("urn:t", "c.xml", false); err != nil {
		t.Fatal(err)
	}
	if got := strings.Join(p.OnlyFrom([]string{"/x/a.xml"}), " "); got != "/x/a.xml /x/b.xml" {
		t.Errorf("with c named by d, which nothing reaches: %q", got)
	}
	if got := reachPackage(t, true).OnlyFrom([]string{"/x/d.xml"}); len(got) != 0 {
		t.Errorf("with an unreadable relationships part: %v", got)
	}
}
