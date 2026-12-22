package main

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestCommittedOutputs fails when a committed generated file is not what
// the tables give.
func TestCommittedOutputs(t *testing.T) {
	if run(true) != 0 {
		t.Error("the JavaScript SDK is stale: run go run ./tools/jssdkgen")
	}
}

// TestWordType holds the type of each type word, and that a word outside
// the table fails.
func TestWordType(t *testing.T) {
	enum := []string{"a", "b"}
	for _, c := range []struct {
		field cli.FieldDoc
		want  string // "" is an error
	}{
		{cli.FieldDoc{Type: "address"}, "string"},
		{cli.FieldDoc{Type: "integer"}, "number"},
		{cli.FieldDoc{Type: "string", Enum: enum}, `"a" | "b"`},
		{cli.FieldDoc{Type: "list of string", Enum: enum}, `readonly ("a" | "b")[]`},
		{cli.FieldDoc{Type: "before|after"}, `"before" | "after"`},
		{cli.FieldDoc{Type: "list of 2 numbers"}, "readonly number[]"},
		{cli.FieldDoc{Type: "rows of values"}, "readonly (readonly Json[])[]"},
		{cli.FieldDoc{Type: "object"}, "Json"},
		{cli.FieldDoc{Type: "string|number"}, ""},
		{cli.FieldDoc{Type: "colour"}, ""},
		{cli.FieldDoc{Type: "integer", Enum: enum}, ""},
	} {
		got, err := (&typer{names: map[string]bool{}}).word("x.y", c.field, c.field.Type)
		if got != c.want || (err == nil) != (c.want != "") {
			t.Errorf("%q %v: got %q, %v, want %q", c.field.Type, c.field.Enum, got, err, c.want)
		}
	}
}

// TestCommandShapes holds commands whose table facts have no JavaScript
// form to an error.
func TestCommandShapes(t *testing.T) {
	for name, c := range map[string]*cli.Command{
		"no document argument": {Name: "read", Args: []string{"plan"}, JSON: true, Summary: "x"},
		"unknown argument":     {Name: "read", Args: []string{"a.docx", "colour"}, JSON: true, Summary: "x"},
		"unknown flag value":   {Name: "read", Args: []string{"a.docx"}, Flags: []cli.Flag{{Name: "f", Value: "colour"}}, JSON: true, Summary: "x"},
		"no summary":           {Name: "read", Args: []string{"a.docx"}, JSON: true},
	} {
		if ms, err := commandMethods("docx", c); err == nil {
			t.Errorf("%s: got %v, want an error", name, ms)
		}
	}
}
