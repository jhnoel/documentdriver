package read

// shareCellProperties interns repeated cell properties and row layouts in first
// occurrence order. Encode sorts keys and preserves empty objects and strings.
func shareCellProperties(value Object) error {
	type entry struct {
		props Object
		cells []Object
		size  int
	}
	var ordered []*entry
	seen := map[string]*entry{}
	tables, _ := value["tables"].([]any)
	for _, t := range tables {
		table, _ := t.(Object)
		rows, _ := table["rows"].([]any)
		for _, r := range rows {
			row, _ := r.(Object)
			cells, _ := row["cells"].([]any)
			for _, c := range cells {
				cell, _ := c.(Object)
				props, ok := cell["properties"].(Object)
				if !ok {
					continue
				}
				key, err := Encode(props, false)
				if err != nil {
					return err
				}
				e := seen[key]
				if e == nil {
					e = &entry{props: props, size: len(key)}
					seen[key] = e
					ordered = append(ordered, e)
				}
				e.cells = append(e.cells, cell)
			}
		}
	}
	var pool []any
	for _, e := range ordered {
		// Leave small repeats inline when the dictionary would cost more.
		if (len(e.cells)-1)*(e.size-6) < 40 {
			continue
		}
		for _, cell := range e.cells {
			cell["properties"] = int64(len(pool))
		}
		pool = append(pool, e.props)
	}
	// Compare complete rows after interning cells. References always point
	// directly at the first full row and never cross a table boundary.
	for _, item := range tables {
		table, _ := item.(Object)
		rows, _ := table["rows"].([]any)
		first := map[string]int{}
		for i, row := range rows {
			key, err := Encode(row, false)
			if err != nil {
				return err
			}
			if len(key) <= 32 {
				continue
			}
			if n := first[key]; n != 0 {
				rows[i] = Object{"same_as_row": n}
			} else {
				first[key] = i + 1
			}
		}
	}
	if len(pool) > 0 {
		value["cell_properties"] = pool
	}
	return nil
}
