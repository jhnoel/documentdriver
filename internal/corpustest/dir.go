package corpustest

import (
	"fmt"
	"os"
	"testing"
)

// Dir returns the corpus directory named by the environment variable
// env, following the corpus rule of AGENTS.md: unset, it returns "" and
// the caller skips (saying which variable to set); set, it returns the
// value, and fails t when the value is not a directory. There is no
// default directory: a corpus suite runs only when its variable is set,
// as make corpus sets it.
func Dir(t testing.TB, env string) string {
	t.Helper()
	dir, err := dirOf(env)
	if err != nil {
		t.Fatal(err)
	}
	return dir
}

// dirOf is Dir without the test: "" and no error when env is unset, the
// value when it names a directory, and an error when it does not.
func dirOf(env string) (string, error) {
	dir := os.Getenv(env)
	if dir == "" {
		return "", nil
	}
	fi, err := os.Stat(dir) //nolint:gosec // G703: the corpus directory is the developer's own test variable, never a document-supplied path
	if err != nil {
		return "", fmt.Errorf("%s=%s: %w", env, dir, err)
	}
	if !fi.IsDir() {
		return "", fmt.Errorf("%s=%s: not a directory", env, dir)
	}
	return dir, nil
}
