package apply

import (
	"os"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestScalingChangedNames: reporting n changed sheet-scoped names in a
// workbook of n names (finishUnits) is linear: one lookup per name, not
// a scan of every name per changed name. The lookup is alloc-free, so
// the time row (TimeScales) is the guard; Scales keeps bytes and
// allocations honest.
func TestScalingChangedNames(t *testing.T) {
	xlsxtest.Skip(t, func() {
		setup := func(n int) (func() error, error) {
			data, err := os.ReadFile(namesBook(t, n)) //nolint:gosec // test input
			if err != nil {
				return nil, err
			}
			units := make([]ops.Unit, n)
			for i := range units {
				units[i] = ops.Unit{Kind: ops.UnitName, ID: model.NameID("Budget", "Name_"+strconv.Itoa(i+1))}
			}
			return func() error {
				res := &Result{Units: units}
				if err := finishUnits(res, data); err != nil {
					return err
				}
				if len(res.ChangedIDs) != n {
					t.Fatalf("reported %d of %d names", len(res.ChangedIDs), n)
				}
				return nil
			}, nil
		}
		laws.Scales(t, "xlsx apply changed names", setup)
		laws.TimeScales(t, "xlsx apply changed names", setup)
	})
}
