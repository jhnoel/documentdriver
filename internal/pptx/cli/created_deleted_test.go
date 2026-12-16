package pptxcli

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestCreatedThenDeleted checks hunt2 finding 8 through the command
// line: an object a plan adds and deletes again is not in deleted (only
// what the input had is), its alias leaves aliases (an alias names an
// address to use after the plan), and the plan is a no-op; an alias
// to an object that stays is kept.
func TestCreatedThenDeleted(t *testing.T) {
	deck := testdeck.Diagram(t)
	before, err := os.ReadFile(deck)
	if err != nil {
		t.Fatal(err)
	}
	plan := filepath.Join(t.TempDir(), "plan.json")
	text := `{"ops":[{"op":"object.add","at":"slide1","kind":"shape","name":"A","geom":"rect","box":[0,0,9,9],"as":"a"},` +
		`{"op":"object.add","at":"slide1","kind":"shape","name":"B","geom":"rect","box":[20,0,9,9],"as":"b"},` +
		`{"op":"object.delete","at":"$a"}]}`
	if err := os.WriteFile(plan, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	var out, errb bytes.Buffer
	if code := run([]string{"apply", deck, plan, "--dry-run"}, &out, &errb); code != 0 {
		t.Fatalf("exit %d: %s", code, errb.String())
	}
	var res struct {
		Aliases map[string]string `json:"aliases"`
		Deleted []string          `json:"deleted"`
	}
	if err := json.Unmarshal(out.Bytes(), &res); err != nil {
		t.Fatalf("%v\n%s", err, out.String())
	}
	if _, ok := res.Aliases["a"]; ok || res.Aliases["b"] == "" || len(res.Aliases) != 1 {
		t.Errorf("aliases = %v, want only b", res.Aliases)
	}
	if len(res.Deleted) != 0 {
		t.Errorf("deleted = %q, want []", res.Deleted)
	}

	// Made and deleted alone: a no-op.
	text = `{"ops":[{"op":"object.add","at":"slide1","kind":"shape","name":"A","geom":"rect","box":[0,0,9,9],"as":"a"},{"op":"object.delete","at":"$a"}]}`
	if err := os.WriteFile(plan, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	out.Reset()
	if code := run([]string{"apply", deck, plan}, &out, &errb); code != 0 {
		t.Fatalf("exit %d: %s", code, errb.String())
	}
	var noop struct {
		NewBase string            `json:"new_base"`
		Saved   *string           `json:"saved"`
		Aliases map[string]string `json:"aliases"`
		Deleted []string          `json:"deleted"`
		Parts   []string          `json:"parts"`
	}
	if err := json.Unmarshal(out.Bytes(), &noop); err != nil {
		t.Fatalf("%v\n%s", err, out.String())
	}
	after, err := os.ReadFile(deck)
	if err != nil {
		t.Fatal(err)
	}
	if noop.Saved != nil || len(noop.Parts) != 0 || noop.NewBase != cli.Hash(before) || !bytes.Equal(before, after) ||
		len(noop.Aliases) != 0 || !slices.Equal(noop.Deleted, []string{}) {
		t.Errorf("made and deleted: %s", out.String())
	}
}
