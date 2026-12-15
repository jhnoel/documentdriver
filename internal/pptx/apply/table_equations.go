package apply

import (
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// deletedCellEquations returns the addresses of the equations, as the
// input pre shows them (slide3/s17/row:2/cell:1/equation:1), of the
// table cells the plan's row and column deletes removed from table o of
// pre, in the input's row then cell order. A cell goes exactly when its
// row or its column does (ops.Tx.DeletedLines); its equations go with
// it, while those of cells a delete only moved are followed, not listed.
func deletedCellEquations(tx *ops.Tx, pre *model.Slide, o *model.Object) ([]string, error) {
	if o.Table == nil {
		return nil, nil
	}
	rows, cols := tx.DeletedLines(pre.Name + "/" + o.ID)
	if len(rows) == 0 && len(cols) == 0 {
		return nil, nil
	}
	var out []string
	for i, row := range o.Table.Cells {
		for k, c := range row {
			if !c.HasText || (!rows[i] && !cols[k]) {
				continue
			}
			b, err := text.Parse(c.HTML)
			if err != nil {
				return nil, err
			}
			for _, p := range b.Paras {
				for _, r := range p.Runs {
					if r.Ref != "" {
						out = append(out, r.Ref)
					}
				}
			}
		}
	}
	return out, nil
}
