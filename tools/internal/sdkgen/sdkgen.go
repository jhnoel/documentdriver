// Package sdkgen writes the generated files of an SDK and checks that
// the committed ones are what its generator gives
// (tools/pysdkgen, tools/jssdkgen).
package sdkgen

import (
	"bytes"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/repo"
)

// Tree is where a generator's files are and how they are known.
type Tree struct {
	// Tool is the generator's name, tools/<Tool>.
	Tool string
	// Dir is the directory every generated file is under, relative to
	// the repository root and ending in a slash.
	Dir string
	// Exts are the extensions of generated files.
	Exts []string
	// Marker is the first line of every generated file. A file under Dir
	// that starts with it and is not generated any more is stale.
	Marker string
}

// generates reports whether a file of this name may be a generated one.
func (t Tree) generates(name string) bool {
	return slices.ContainsFunc(t.Exts, func(e string) bool { return strings.HasSuffix(name, e) })
}

// Merge joins the outputs of a tree's generators, by
// repository-relative path, and checks each is under Dir and starts with
// Marker.
func (t Tree) Merge(generators ...func() (map[string][]byte, error)) (map[string][]byte, error) {
	all := map[string][]byte{}
	for _, gen := range generators {
		files, err := gen()
		if err != nil {
			return nil, err
		}
		for name, data := range files {
			if _, twice := all[name]; twice {
				return nil, fmt.Errorf("%s is generated twice", name)
			}
			if !strings.HasPrefix(name, t.Dir) || !t.generates(name) || !bytes.HasPrefix(data, []byte(t.Marker)) {
				return nil, fmt.Errorf("%s: a generated file is a %s file under %s that starts with the marker line", name, strings.Join(t.Exts, " or "), t.Dir)
			}
			all[name] = data
		}
	}
	return all, nil
}

// stale returns the problems of the committed files against want: a
// file that is missing or differs, and a file under the tree that
// carries the marker but is not in want.
func (t Tree) stale(root string, want map[string][]byte) ([]string, error) {
	var problems []string
	for _, name := range slices.Sorted(maps.Keys(want)) {
		got, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(name))) //nolint:gosec // G304: a path of the repository's own package
		if err != nil || !bytes.Equal(got, want[name]) {
			problems = append(problems, name+" is stale")
		}
	}
	err := filepath.WalkDir(filepath.Join(root, filepath.FromSlash(t.Dir)), func(p string, d os.DirEntry, err error) error {
		if err != nil || d.IsDir() || !t.generates(p) {
			return err
		}
		rel, err := filepath.Rel(root, p)
		if err != nil {
			return err
		}
		b, err := os.ReadFile(p) //nolint:gosec // G304: a file of the repository's own package
		if err != nil {
			return err
		}
		if _, ok := want[filepath.ToSlash(rel)]; !ok && bytes.HasPrefix(b, []byte(t.Marker)) {
			problems = append(problems, filepath.ToSlash(rel)+" is no longer generated; delete it")
		}
		return nil
	})
	return problems, err
}

// write writes the generated files under root, making their directories.
func write(root string, files map[string][]byte) error {
	for name, data := range files {
		path := filepath.Join(root, filepath.FromSlash(name))
		if err := os.MkdirAll(filepath.Dir(path), 0o750); err != nil {
			return err
		}
		if err := os.WriteFile(path, data, 0o644); err != nil { //nolint:gosec // G306: source files of the repository
			return err
		}
	}
	return nil
}

// Run writes files, or with check only compares them with the committed
// ones, and returns the process's exit code: 1 when one is stale.
func (t Tree) Run(files map[string][]byte, check bool) int {
	fail := func(err error) int {
		fmt.Fprintf(os.Stderr, "%s: %v\n", t.Tool, err)
		return 1
	}
	root, err := repo.Root()
	if err != nil {
		return fail(err)
	}
	if !check {
		if err := write(root, files); err != nil {
			return fail(err)
		}
	}
	problems, err := t.stale(root, files)
	if err != nil {
		return fail(err)
	}
	for _, p := range problems {
		fmt.Fprintf(os.Stderr, "%s: %s; run go run ./tools/%s\n", t.Tool, p, t.Tool)
	}
	if len(problems) > 0 {
		return 1
	}
	return 0
}
