package xlsxcli

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// OpDocs returns the reference of every operation `xlsx help ops`
// lists, as help prints it: the facts tools/pysdkgen generates the
// Python package's plan builder from.
func OpDocs() []cli.OpDoc {
	docs := make([]cli.OpDoc, 0, len(ops.Ops))
	for i := range ops.Ops {
		docs = append(docs, operationDoc(&ops.Ops[i]))
	}
	return docs
}
