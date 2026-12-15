package create

import (
	"strings"
	"testing"
)

// TestCreateTabFormat: ruling R1 (read after write) for create: a tab
// has the formatting of the markup it sits in, not that of the text
// before it, so read of the created document shows the paragraph as
// sent.
func TestCreateTabFormat(t *testing.T) {
	const tab = `<span data-tab="true">	</span>`
	for _, in := range []string{
		`<b>How</b><i>` + tab + `</i>2`,
		`<b>How</b>` + tab + `2`,
		`<a href="https://e.example/"><b>How</b>` + tab + `</a>2`,
		`<a href="https://e.example/"><b>How</b></a><i>` + tab + `</i>2`,
	} {
		m := roundTrip(t, `<p>`+in+`</p>`)
		if !strings.Contains(m, `>`+in+`</p>`) {
			t.Errorf("create %s reads %s", in, m)
		}
	}
}
