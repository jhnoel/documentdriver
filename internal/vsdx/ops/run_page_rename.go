package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Run applies page.rename: the name read shows for the page is a
// no-op (NameU is kept); any other name sets Name and NameU, and what
// names the page by its name follows.
func (s *PageRenameSpec) Run(ws *edit.Workspace, aliases map[string]string, _ string, _ ids.Source) (string, []string, []string, string, error) {
	addr, err := resolvePage(s.At, aliases)
	if err != nil {
		return "", nil, nil, "", err
	}
	if s.Name == "" {
		return "", nil, nil, "", cli.Errorf(cli.CodeInvalidOperation, "name", "name must not be empty")
	}
	if shown, ok := shownPageName(ws, addr); ok && shown == s.Name {
		return "", nil, nil, "", nil
	}
	changed, err := ws.RenamePage(addr, s.Name)
	if err != nil {
		return "", nil, nil, "", renameRefusal(err, s.Name)
	}
	return "", append([]string{addr}, changed...), nil, "", nil
}

// shownPageName returns the name read shows for the page at addr
// (its stored Name), false when the page is not in the drawing's
// page list: a rename to it writes nothing, so NameU is kept.
func shownPageName(ws *edit.Workspace, addr string) (string, bool) {
	a, err := vsd.Parse(addr)
	if err != nil || a.Kind != vsd.KindPage {
		return "", false
	}
	seen := 0
	for _, p := range ws.Doc().Pages {
		if p.ID != a.Container {
			continue
		}
		seen++
		if seen == a.PageDup {
			return p.Name, true
		}
	}
	return "", false
}

// renameRefusal maps a duplicate-name edit error to operation_failed.
func renameRefusal(err error, name string) error {
	if err != nil && strings.Contains(err.Error(), "already used") {
		return cli.Errorf(cli.CodeOperationFailed, "name", "page name %q is already used", name)
	}
	return err
}
