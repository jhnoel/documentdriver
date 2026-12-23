package main

import (
	"errors"
	"os"
	"path/filepath"
)

// toolName is the program's name, on a command line and in the names
// of the packages and files of a release.
const toolName = "documentdriver"

// formatNames are the program's formats, sorted.
var formatNames = []string{"docx", "pptx", "vsdx", "xlsx"}

// commandNames are every command some format has, and help, sorted: what
// may follow the program's name when the format is left out. The Python
// package checks a caller's strings against both lists.
var commandNames = []string{"apply", "create", "diff", "find", "help", "media", "read", "render", "validate", "xml"}

// spell returns the command line of format for rest ("help ops"); format
// is "" for the program's own commands.
func spell(format, rest string) string {
	if format == "" {
		return toolName + " " + rest
	}
	return toolName + " " + format + " " + rest
}

// repoRoot returns the root of the repository around the working
// directory: the nearest directory that holds Cargo.lock and packaging.
func repoRoot() (string, error) {
	dir, err := os.Getwd()
	if err != nil {
		return "", err
	}
	for {
		_, lock := os.Stat(filepath.Join(dir, "Cargo.lock"))
		_, pack := os.Stat(filepath.Join(dir, "packaging"))
		if lock == nil && pack == nil {
			return dir, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return "", errors.New("not inside the documentdriver repository (no Cargo.lock beside packaging/ in any parent directory)")
		}
		dir = parent
	}
}
