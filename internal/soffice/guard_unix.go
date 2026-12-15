//go:build unix

package soffice

import (
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
)

// watchdog is the /bin/sh script every command runs under. Its
// arguments are the number of pipe paths, the paths, then the command.
// It starts a watcher in the background, in the command's process group,
// that blocks reading fd 3, then execs the command (so the command keeps
// the shell's process id, exit status and group) with fd 3 closed. fd 3
// is the read end of a pipe whose only write end the calling Go process
// holds (Go opens pipes close-on-exec, so no other child inherits it);
// when that process dies, however it dies, the kernel closes the write
// end, the watcher's read returns at end of file, and the watcher removes
// the run's LibreOffice pipes and kills the whole group, itself included.
// (The removal comes first because the kill ends the watcher too; a pipe
// LibreOffice makes in between is left stale, and the next Run with that
// profile removes it at its start.) While Run is live, Run itself kills the group after the
// command, the watcher with it.
const watchdog = `n=$1; shift; pipes=
while [ "$n" -gt 0 ]; do pipes="$pipes
$1"; shift; n=$((n-1)); done
(
	read -r _ <&3
	IFS='
'
	for p in $pipes; do [ -S "$p" ] && rm -f "$p"; done
	kill -KILL 0
) </dev/null >/dev/null 2>&1 &
exec "$@" 3<&-
`

// guard starts a command under the watchdog and owns the pipe whose
// write end keeps the watchdog's watcher waiting.
type guard struct {
	path  string
	args  []string
	pipes []string // LibreOffice IPC pipes of the run, removed when stale
	r, w  *os.File // the watch pipe: r goes to the child as fd 3, w stays here
}

// newGuard makes the watch pipe for running path with args and works
// out the run's LibreOffice pipe paths (removing stale ones now).
func newGuard(path string, args []string) (*guard, error) {
	pipes, err := runPipes(args)
	if err != nil {
		return nil, err
	}
	r, w, err := os.Pipe()
	if err != nil {
		return nil, fmt.Errorf("soffice: watch pipe: %w", err)
	}
	return &guard{path: path, args: args, pipes: pipes, r: r, w: w}, nil
}

// command returns the /bin/sh command that runs the watchdog over path
// with args, with the read end of the watch pipe as fd 3.
func (g *guard) command(ctx context.Context) *exec.Cmd {
	argv := []string{"-c", watchdog, "soffice-watchdog", fmt.Sprint(len(g.pipes))}
	argv = append(argv, g.pipes...)
	argv = append(argv, g.path)
	argv = append(argv, g.args...)
	cmd := exec.CommandContext(ctx, "/bin/sh", argv...) //nolint:gosec // G204: the binaries are configured by the caller, never taken from a document
	cmd.ExtraFiles = []*os.File{g.r}
	return cmd
}

// started closes this process's copy of the read end once the child has
// its own (or failed to start).
func (g *guard) started() {
	if g.r != nil {
		_ = g.r.Close()
		g.r = nil
	}
}

// close releases the watch pipe, after Run killed the group, and removes
// the run's LibreOffice pipes that are left with no listener.
func (g *guard) close() error {
	g.started()
	var errs []error
	if err := g.w.Close(); err != nil {
		errs = append(errs, fmt.Errorf("soffice: close watch pipe: %w", err))
	}
	for _, p := range g.pipes {
		if err := removeStale(p); err != nil {
			errs = append(errs, err)
		}
	}
	return errors.Join(errs...)
}
