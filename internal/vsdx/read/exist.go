package read

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Exist is the hint of an address of kind (a page or a master) that the
// drawing input does not have: those it has. It is "" for a drawing that
// cannot be read.
func Exist(input []byte, kind vsd.Kind) string {
	pkg, d, _, err := openDoc(input)
	if err != nil {
		return ""
	}
	defer pkg.Close()
	return exist(d, kind)
}

// exist is Exist for an open drawing. Pages that share an ID are told
// apart as read does (page5, page5~2).
func exist(d *doc.Document, kind vsd.Kind) string {
	if kind == vsd.KindMaster {
		ids := make([]string, len(d.Masters))
		for i := range d.Masters {
			ids[i] = vsd.MasterID(d.Masters[i].ID)
		}
		return cli.Exist("masters", ids)
	}
	ids := make([]string, len(d.Pages))
	seen := map[uint32]int{}
	for i := range d.Pages {
		id := d.Pages[i].ID
		seen[id]++
		ids[i] = vsd.PageID(id, seen[id])
	}
	return cli.Exist("pages", ids)
}
