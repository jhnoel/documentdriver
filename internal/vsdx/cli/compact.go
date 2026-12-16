package vsdxcli

import (
	"bytes"
	"encoding/json"
	"fmt"
)

// compactResult returns the edit result b (plan.Result's one key per
// line layout) as compact JSON, the default layout of contract §2;
// cli.WriteJSON re-indents it for --pretty.
func compactResult(b []byte) ([]byte, error) {
	var out bytes.Buffer
	if err := json.Compact(&out, b); err != nil {
		return nil, fmt.Errorf("vsdx: compact the result: %w", err)
	}
	return out.Bytes(), nil
}
