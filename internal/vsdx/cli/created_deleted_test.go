package vsdxcli

import (
	"bytes"
	"encoding/json"
	"os"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// createdDeletedResult is the part of the edit result the
// create-then-delete rows check.
type createdDeletedResult struct {
	Base    string            `json:"base"`
	NewBase string            `json:"new_base"`
	Saved   *string           `json:"saved"`
	Aliases map[string]string `json:"aliases"`
	Deleted []string          `json:"deleted"`
	Parts   []string          `json:"parts"`
}

// TestCreatedThenDeleted checks hunt2 finding 8 through the command
// line: a plan that makes something and deletes it again in the same
// plan is a no-op when the bytes come out the same (no saved, parts
// [], new_base equal to base, the file untouched), deleted lists only
// what the input had (docs/contract.md §4), and an alias to what a
// later op deleted leaves aliases.
func TestCreatedThenDeleted(t *testing.T) {
	for _, tc := range []struct {
		name, plan string
		noop       bool
		deleted    []string
		aliases    map[string]string
	}{
		{name: "page", plan: `{"ops":[{"op":"page.add","name":"P2","as":"p"},{"op":"page.delete","at":"$p"}]}`,
			noop: true, deleted: []string{}, aliases: map[string]string{}},
		{name: "object", plan: `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[10,10,100,40],"as":"a"},{"op":"object.delete","at":"$a"}]}`,
			noop: true, deleted: []string{}, aliases: map[string]string{}},
		{name: "object kept, input object deleted", plan: `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[10,10,100,40],"as":"a"},{"op":"object.add","at":"page0","geom":"rect","box":[200,10,100,40],"as":"b"},{"op":"object.delete","at":"$a"},{"op":"object.delete","at":"page0/s1"}]}`,
			deleted: []string{"page0/s1"}, aliases: map[string]string{"b": "page0/s3"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			in := drawingFile(t)
			before, err := os.ReadFile(in)
			if err != nil {
				t.Fatal(err)
			}
			code, out, errs := runCLI(t, "apply", in, planFile(t, tc.plan))
			if code != cli.ExitOK {
				t.Fatalf("apply: exit %d %+v", code, errs)
			}
			var res createdDeletedResult
			if err := json.Unmarshal([]byte(out), &res); err != nil {
				t.Fatalf("result %s: %v", out, err)
			}
			if !slices.Equal(res.Deleted, tc.deleted) {
				t.Errorf("deleted = %q, want %q", res.Deleted, tc.deleted)
			}
			if len(res.Aliases) != len(tc.aliases) {
				t.Errorf("aliases = %v, want %v", res.Aliases, tc.aliases)
			}
			for k, v := range tc.aliases {
				if res.Aliases[k] != v {
					t.Errorf("aliases = %v, want %v", res.Aliases, tc.aliases)
				}
			}
			after, err := os.ReadFile(in)
			if err != nil {
				t.Fatal(err)
			}
			if !tc.noop {
				if res.Saved == nil || len(res.Parts) == 0 || res.NewBase == res.Base {
					t.Errorf("a plan that changes the drawing: %s", out)
				}
				return
			}
			if res.Saved != nil || len(res.Parts) != 0 || res.NewBase != res.Base {
				t.Errorf("a no-op reports a save: %s", out)
			}
			if !bytes.Equal(before, after) {
				t.Errorf("a no-op changed the file")
			}
		})
	}
}
