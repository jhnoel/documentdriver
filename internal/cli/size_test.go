package cli

import (
	"encoding/json"
	"errors"
	"math"
	"runtime"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// spaced is a json.Marshaler whose output carries whitespace and HTML
// characters, which the encoder compacts (and, with HTML escaping off,
// keeps) before counting.
type spaced struct{ s string }

// MarshalJSON returns a padded object holding s.
func (p spaced) MarshalJSON() ([]byte, error) {
	b, err := json.Marshal(p.s)
	if err != nil {
		return nil, err
	}
	return []byte("{ \"s\" :\t" + string(b) + " ,\n \"t\": [ 1 , 2 ] }\n"), nil
}

// failing is a json.Marshaler that always fails.
type failing struct{}

// MarshalJSON returns an error.
func (failing) MarshalJSON() ([]byte, error) { return nil, errors.New("no") }

// sizeEntry is a list entry shaped like a reader's: nested struct,
// omitempty, a slice through NonNil, a raw message and a map.
type sizeEntry struct {
	ID     string            `json:"id"`
	Text   string            `json:"text,omitempty"`
	N      int               `json:"n"`
	F      float64           `json:"f"`
	Inner  *sizeInner        `json:"inner,omitempty"`
	List   []string          `json:"list"`
	Nil    []string          `json:"nil"`
	Raw    json.RawMessage   `json:"raw,omitempty"`
	Attrs  map[string]string `json:"attrs,omitempty"`
	Custom spaced            `json:"custom"`
}

// sizeInner is the nested part of sizeEntry.
type sizeInner struct {
	A string  `json:"a"`
	B []int   `json:"b"`
	C *string `json:"c"`
}

// sizeTexts are strings each needing a different escape, or none.
var sizeTexts = []string{
	"", "plain", `"`, `\`, "<a href='x'>&amp;</a>", "  ", "\x00\x01\x1f\x7f",
	"\n\r\t\b\f", "\xff\xfe invalid", "é😀", "퟿", strings.Repeat("x", 300),
}

// sizeValues returns values of the shapes cli marshals: scalars,
// strings with escapes, nested structs, nil and NonNil slices, maps,
// raw messages, Marshalers and the errors object.
func sizeValues() []any {
	vs := []any{nil, true, 0, -1.5e300, 1e-7, 3.0, uint64(math.MaxUint64), []any{}, map[string]int{"b": 1, "a": 2}}
	var nilSlice []string
	vs = append(vs, nilSlice, NonNil(nilSlice), []string{"a", "b"})
	for _, s := range sizeTexts {
		for _, t := range sizeTexts {
			c := s + t
			vs = append(vs, s+t, spaced{c}, json.RawMessage(" { \"k\" : [ 1 , \"<&>\" ] }\n"))
			vs = append(vs, &sizeEntry{
				ID:     s,
				Text:   t,
				N:      len(c),
				F:      float64(len(s)) / 3,
				Inner:  &sizeInner{A: t, B: []int{len(s), -len(t)}, C: &c},
				List:   NonNil([]string(nil)),
				Raw:    json.RawMessage(`[ "` + strings.Repeat("<>", len(t)%4) + `" , 1 ]`),
				Attrs:  map[string]string{t: s, "z": c},
				Custom: spaced{s},
			})
			vs = append(vs, sizeEntry{ID: c, List: []string{s, t}})
		}
	}
	vs = append(vs,
		Errorf(CodeInvalidPlan, "ops[0].at", "bad <address> %q", "a&b"),
		Errors{Errorf(CodeNotFound, "x", "gone"), Errorf(CodeIO, "", " ")},
		struct {
			Errors Errors `json:"errors"`
		}{Errors{}},
	)
	return vs
}

// TestSizeEqualsMarshal is the property Size promises: for every value
// it is len(Marshal(v)), and it fails exactly when Marshal fails.
func TestSizeEqualsMarshal(t *testing.T) {
	vs := sizeValues()
	vs = append(vs, math.NaN(), math.Inf(1), make(chan int), failing{}, []any{1, failing{}}, map[string]any{"f": func() {}})
	for i, v := range vs {
		b, merr := Marshal(v)
		n, serr := Size(v)
		if (merr == nil) != (serr == nil) {
			t.Errorf("value %d (%T): Marshal err %v, Size err %v", i, v, merr, serr)
			continue
		}
		if merr == nil && n != len(b) {
			t.Errorf("value %d (%T): Size %d, len(Marshal) %d: %s", i, v, n, len(b), b)
		}
		if merr != nil && n != 0 {
			t.Errorf("value %d (%T): Size %d with error %v, want 0", i, v, n, serr)
		}
	}
}

// FuzzSize checks Size against len(Marshal) on arbitrary strings and
// numbers inside the nested entry shape.
func FuzzSize(f *testing.F) {
	for _, s := range sizeTexts {
		f.Add(s, "<&>", int64(len(s)), 0.5)
	}
	f.Fuzz(func(t *testing.T, s, u string, n int64, x float64) {
		c := s + u
		for _, v := range []any{s, spaced{u}, x, &sizeEntry{
			ID: s, Text: u, N: int(n), F: x,
			Inner: &sizeInner{A: u, B: []int{int(n)}, C: &c},
			List:  NonNil([]string(nil)), Attrs: map[string]string{s: u},
			Custom: spaced{c},
		}} {
			b, merr := Marshal(v)
			got, serr := Size(v)
			if (merr == nil) != (serr == nil) {
				t.Fatalf("%#v: Marshal err %v, Size err %v", v, merr, serr)
			}
			if merr == nil && got != len(b) {
				t.Fatalf("%#v: Size %d, len(Marshal) %d", v, got, len(b))
			}
		}
	})
}

// heapBytes returns the bytes fn allocates over runs calls.
func heapBytes(runs int, fn func()) uint64 {
	var before, after runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&before)
	for range runs {
		fn()
	}
	runtime.ReadMemStats(&after)
	return after.TotalAlloc - before.TotalAlloc
}

// TestSizeAllocs holds Size to fewer allocations than Marshal and to
// bytes that do not grow with the value: on an entry four times the
// size, Marshal's bytes grow with the output while Size's stay the
// encoder's fixed cost (counts, never time). Neither is judged under
// the race detector, only logged: sync.Pool drops entries at random
// there, so the encoder allocates its pooled buffers again (Size 8 to
// 10 allocations against Marshal's 10 to 13, where without it they are
// always 5 and 7). make test judges both.
func TestSizeAllocs(t *testing.T) {
	entry := func(k int) *sizeEntry {
		s := strings.Repeat("<cell \"text\"> ", 64*k)
		return &sizeEntry{ID: "A1", Text: s, Inner: &sizeInner{A: s, B: []int{1, 2}}, List: NonNil([]string(nil))}
	}
	small, large := entry(1), entry(4)
	var sink int
	size := func(v any) func() {
		return func() {
			n, err := Size(v)
			if err != nil {
				t.Fatal(err)
			}
			sink += n
		}
	}
	marsh := func(v any) func() {
		return func() {
			b, err := Marshal(v)
			if err != nil {
				t.Fatal(err)
			}
			sink += len(b)
		}
	}
	sa, ma := testing.AllocsPerRun(100, size(large)), testing.AllocsPerRun(100, marsh(large))
	const runs = 200
	sSmall, sLarge := heapBytes(runs, size(small))/runs, heapBytes(runs, size(large))/runs
	mLarge := heapBytes(runs, marsh(large)) / runs
	t.Logf("bytes per call: Size %d (small) %d (large), Marshal %d (large); allocs Size %v Marshal %v", sSmall, sLarge, mLarge, sa, ma)
	if laws.RaceEnabled {
		return
	}
	if sa >= ma {
		t.Errorf("Size: %v allocations per call, Marshal %v; want fewer", sa, ma)
	}
	if sLarge > 2*sSmall+512 {
		t.Errorf("Size allocates %d bytes on the large entry, %d on the small one: it grows with the output", sLarge, sSmall)
	}
	if sLarge >= mLarge/4 {
		t.Errorf("Size allocates %d bytes per call, Marshal %d: want under a quarter", sLarge, mLarge)
	}
	_ = sink
}

// BenchmarkSize sizes 4,000 list entries the way a reader budgets its
// output, through Size.
func BenchmarkSize(b *testing.B) {
	es := benchEntries()
	for b.Loop() {
		total := 0
		for i := range es {
			n, err := Size(&es[i])
			if err != nil {
				b.Fatal(err)
			}
			total += n + 1
		}
	}
}

// BenchmarkSizeMarshal sizes the same entries through len(Marshal), the
// form Size replaces.
func BenchmarkSizeMarshal(b *testing.B) {
	es := benchEntries()
	for b.Loop() {
		total := 0
		for i := range es {
			j, err := Marshal(&es[i])
			if err != nil {
				b.Fatal(err)
			}
			total += len(j) + 1
		}
	}
}

// benchEntry is a list entry shaped like a read's hyperlink entry:
// plain fields, no Marshaler.
type benchEntry struct {
	Ref      string   `json:"ref"`
	Target   string   `json:"target,omitempty"`
	Location string   `json:"location,omitempty"`
	Tooltip  string   `json:"tooltip,omitempty"`
	N        int      `json:"n"`
	F        float64  `json:"f"`
	Tags     []string `json:"tags"`
}

// benchEntries returns 4,000 entries shaped like a read's hyperlink
// list.
func benchEntries() []benchEntry {
	es := make([]benchEntry, 4000)
	for i := range es {
		t := sizeTexts[i%len(sizeTexts)]
		es[i] = benchEntry{Ref: "A" + strings.Repeat("1", i%5+1), Target: "https://example.com/" + t, Tooltip: t, N: i, F: float64(i) / 7, Tags: NonNil([]string(nil))}
	}
	return es
}
