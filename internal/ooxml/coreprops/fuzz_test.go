package coreprops

import (
	"testing"
)

// FuzzRead parses arbitrary bytes as a core properties part: it never
// panics, every property it reads is one of Fields, and a part it reads
// reads the same when parsed again from the same bytes.
func FuzzRead(f *testing.F) {
	f.Add([]byte(officeCore))
	f.Add([]byte(officeHead + `<dc:title/><dc:title>b</dc:title><cp:keywords>a<cp:value>b</cp:value></cp:keywords></cp:coreProperties>`))
	f.Add([]byte(`<cp:coreProperties xmlns:cp="` + NSCore + `"><cp:revision>1</cp:revision></cp:coreProperties>`))
	f.Fuzz(func(t *testing.T, b []byte) {
		p, _, err := Parse(b)
		if err != nil {
			return
		}
		for _, kv := range p.Pairs() {
			if field(kv[0]) == nil {
				t.Fatalf("read unknown property %q", kv[0])
			}
		}
		q, _, err := Parse(b)
		if err != nil || !equalPairs(p.Pairs(), q.Pairs()) {
			t.Fatalf("second parse differs: %v %v (%v)", p.Pairs(), q.Pairs(), err)
		}
	})
}
