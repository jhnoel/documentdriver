package main

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/repo"
)

// TestCommittedOutputs fails when a generated file of the Python
// package is stale, missing, or left behind after it stopped being
// generated: the drift test of docs/python-sdk-design.md.
func TestCommittedOutputs(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	files, err := outputs()
	if err != nil {
		t.Fatal(err)
	}
	problems, err := stale(root, files)
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range problems {
		t.Errorf("%s; run go run ./tools/pysdkgen", p)
	}
}
