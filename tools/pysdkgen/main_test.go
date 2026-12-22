package main

import "testing"

// TestCommittedOutputs fails when a committed generated file differs
// from what the tables give, or is no longer generated.
func TestCommittedOutputs(t *testing.T) {
	if run(true) != 0 {
		t.Error("the Python SDK is stale: run go run ./tools/pysdkgen")
	}
}
