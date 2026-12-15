// Package soffice runs LibreOffice (and the other helper binaries the
// tools call) so that nothing outlives the call: the command runs in its
// own process group, and the whole group is killed on timeout, after it
// exits (soffice starts a soffice.bin child that can stay behind
// otherwise) and, on Unix, when the calling process itself dies (a test
// binary killed by go test -timeout, a CLI killed by its caller). pptx
// render and xlsx --recalc share it.
package soffice

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os/exec"
	"path/filepath"
	"time"
)

// Run executes name with args in dir ("" for the current directory),
// bounded by timeout, and returns its combined output. On timeout the
// error wraps context.DeadlineExceeded. Either way the process group is
// killed before Run returns, and the IPC pipe LibreOffice made for the
// run's -env:UserInstallation profile, left behind when it was killed, is
// removed. On Unix the group is also killed when the calling process dies
// before Run returns (see guard).
func Run(timeout time.Duration, dir, name string, args ...string) (out []byte, err error) {
	path, err := exec.LookPath(name)
	if err != nil {
		return nil, err
	}
	if path, err = filepath.Abs(path); err != nil {
		return nil, err
	}
	g, err := newGuard(path, args)
	if err != nil {
		return nil, err
	}
	defer func() { err = errors.Join(err, g.close()) }()
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()
	cmd := g.command(ctx)
	cmd.Dir = dir
	var buf bytes.Buffer
	cmd.Stdout, cmd.Stderr = &buf, &buf
	setProcessGroup(cmd)
	cmd.WaitDelay = 2 * time.Second
	err = cmd.Start()
	g.started()
	if err == nil {
		err = cmd.Wait()
	}
	// soffice may leave its child behind even on success; reap the group.
	killGroup(cmd)
	if ctx.Err() == context.DeadlineExceeded {
		return buf.Bytes(), fmt.Errorf("timed out after %s: %w", timeout, context.DeadlineExceeded)
	}
	return buf.Bytes(), err
}
