//go:build !unix

package soffice

import (
	"context"
	"os/exec"
)

// setProcessGroup does nothing on non-Unix systems.
func setProcessGroup(cmd *exec.Cmd) {}

// killGroup kills the command's process if it has started.
func killGroup(cmd *exec.Cmd) {
	if cmd.Process != nil {
		_ = cmd.Process.Kill()
	}
}

// guard runs the command directly on non-Unix systems: nothing kills it
// when the calling process dies.
type guard struct {
	path string
	args []string
}

// newGuard returns the guard of path run with args.
func newGuard(path string, args []string) (*guard, error) {
	return &guard{path: path, args: args}, nil
}

// command returns the command that runs path with args.
func (g *guard) command(ctx context.Context) *exec.Cmd {
	return exec.CommandContext(ctx, g.path, g.args...) //nolint:gosec // G204: the binaries are configured by the caller, never taken from a document
}

// started does nothing on non-Unix systems.
func (g *guard) started() {}

// close does nothing on non-Unix systems.
func (g *guard) close() error { return nil }
