//go:build unix

package soffice

import (
	"bytes"
	"context"
	"errors"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"testing"
	"time"
)

// helperEnv names the environment variable that turns TestHelperRun into
// the child process of the orphan tests; its value is the directory the
// child works in.
const helperEnv = "SOFFICE_ORPHAN_HELPER"

// TestHelperRun is not a test of its own: the orphan tests start the test
// binary again with helperEnv set, and in that child it calls Run on the
// command its files name and blocks there until the parent kills it.
func TestHelperRun(t *testing.T) {
	dir := os.Getenv(helperEnv)
	if dir == "" {
		t.Skip("helper of the orphan tests")
	}
	b, err := os.ReadFile(filepath.Join(dir, "args")) //nolint:gosec // G304: the parent test's own temporary file
	if err != nil {
		t.Fatal(err)
	}
	args := strings.Split(strings.TrimRight(string(b), "\n"), "\n")
	if err := os.WriteFile(filepath.Join(dir, "helper.pid"), []byte(strconv.Itoa(os.Getpid())), 0o600); err != nil {
		t.Fatal(err)
	}
	out, err := Run(5*time.Minute, dir, args[0], args[1:]...)
	t.Fatalf("Run returned before the parent killed the helper: %q, %v", out, err)
}

// startHelper starts the test binary as the TestHelperRun child in dir,
// running args through Run, and returns it; the test kills it at the end
// if it is still running.
func startHelper(t *testing.T, dir string, args ...string) *exec.Cmd {
	t.Helper()
	if err := os.WriteFile(filepath.Join(dir, "args"), []byte(strings.Join(args, "\n")+"\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	child := exec.Command(os.Args[0], "-test.run=^TestHelperRun$", "-test.count=1", "-test.timeout=10m") //nolint:gosec // G204: the test binary itself
	child.Env = append(os.Environ(), helperEnv+"="+dir)
	var out bytes.Buffer
	child.Stdout, child.Stderr = &out, &out
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		_ = child.Process.Kill()
		_ = child.Wait()
		if t.Failed() {
			t.Logf("helper output:\n%s", out.String())
		}
	})
	return child
}

// waitPID waits up to limit for file to hold a process id and returns it.
func waitPID(t *testing.T, file string, limit time.Duration) int {
	t.Helper()
	deadline := time.Now().Add(limit)
	for {
		b, err := os.ReadFile(file) //nolint:gosec // G304: the test's own temporary file
		if err == nil {
			if pid, err := strconv.Atoi(strings.TrimSpace(string(b))); err == nil && pid > 0 {
				return pid
			}
		}
		if time.Now().After(deadline) {
			t.Fatalf("no process id in %s after %s", file, limit)
		}
		time.Sleep(20 * time.Millisecond)
	}
}

// gone reports whether the process (pid > 0) or process group (pid < 0)
// has no live member left, waiting up to limit for it to go.
func gone(pid int, limit time.Duration) bool {
	deadline := time.Now().Add(limit)
	for syscall.Kill(pid, 0) == nil {
		if time.Now().After(deadline) {
			return false
		}
		time.Sleep(20 * time.Millisecond)
	}
	return true
}

// killHelper kills the helper child with SIGKILL, as the go tool does to
// a test binary past its -timeout, and reaps it.
func killHelper(t *testing.T, child *exec.Cmd) {
	t.Helper()
	if err := child.Process.Signal(syscall.SIGKILL); err != nil {
		t.Fatal(err)
	}
	_ = child.Wait()
}

// TestRunDiesWithParent: when the process that called Run is killed with
// SIGKILL, the command it started and the command's own child (as soffice
// starts soffice.bin) are gone within seconds, not left as orphans of
// init. The command is a fake soffice script that writes both process ids
// and sleeps.
func TestRunDiesWithParent(t *testing.T) {
	dir := t.TempDir()
	fake := filepath.Join(dir, "fake-soffice")
	script := "#!/bin/sh\nsleep 300 &\necho $! > child.pid\necho $$ > cmd.pid\nwait\n"
	if err := os.WriteFile(fake, []byte(script), 0o700); err != nil { //nolint:gosec // G306: the fake must be executable
		t.Fatal(err)
	}
	child := startHelper(t, dir, fake)
	cmdPID := waitPID(t, filepath.Join(dir, "cmd.pid"), 10*time.Second)
	sleepPID := waitPID(t, filepath.Join(dir, "child.pid"), 10*time.Second)
	killHelper(t, child)
	for _, pid := range []int{cmdPID, sleepPID} {
		if !gone(pid, 5*time.Second) {
			_ = syscall.Kill(pid, syscall.SIGKILL)
			t.Errorf("process %d outlived the killed caller of Run", pid)
		}
	}
}

// TestRunRemovesStalePipeOnTimeout: the OSL pipe socket a LibreOffice of
// the run left behind (soffice killed by the timeout cannot remove it) is
// removed before Run returns. The fake soffice cannot make a socket, so
// the test makes a stale one at the run's pipe path while the fake runs.
func TestRunRemovesStalePipeOnTimeout(t *testing.T) {
	dir := t.TempDir()
	fake := filepath.Join(dir, "fake-soffice")
	if err := os.WriteFile(fake, []byte("#!/bin/sh\necho $$ > \"$(dirname \"$0\")/cmd.pid\"\nexec sleep 300\n"), 0o700); err != nil { //nolint:gosec // G306: the fake must be executable
		t.Fatal(err)
	}
	install := "file://" + filepath.Join(dir, "profile")
	sock := pipePaths(install)[0]
	t.Cleanup(func() { _ = os.Remove(sock) })
	done := make(chan error, 1)
	go func() {
		_, err := Run(3*time.Second, dir, fake, "-env:UserInstallation="+install, "--headless")
		done <- err
	}()
	waitPID(t, filepath.Join(dir, "cmd.pid"), 10*time.Second)
	makeStaleSocket(t, sock)
	if err := <-done; !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("got %v, want a timeout", err)
	}
	if _, err := os.Lstat(sock); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("stale pipe %s left behind after the timeout: %v", sock, err)
	}
}

// TestRunKeepsLivePipe: a pipe that has a listener when Run starts
// belongs to another LibreOffice using the same profile, and Run leaves
// it alone: neither Run's own cleanup nor the watchdog when the caller of
// Run is killed removes it.
func TestRunKeepsLivePipe(t *testing.T) {
	dir := t.TempDir()
	install := "file://" + filepath.Join(dir, "profile")
	sock := pipePaths(install)[0]
	l, err := net.Listen("unix", sock)
	if err != nil {
		t.Fatalf("listen at %s: %v", sock, err)
	}
	t.Cleanup(func() { _ = l.Close() })
	if _, err := Run(5*time.Second, dir, "/bin/sh", "-c", "exit 0", "-env:UserInstallation="+install); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Lstat(sock); err != nil {
		t.Fatalf("live pipe %s removed by Run: %v", sock, err)
	}
	fake := filepath.Join(dir, "fake-soffice")
	if err := os.WriteFile(fake, []byte("#!/bin/sh\necho $$ > cmd.pid\nexec sleep 300\n"), 0o700); err != nil { //nolint:gosec // G306: the fake must be executable
		t.Fatal(err)
	}
	child := startHelper(t, dir, fake, "-env:UserInstallation="+install)
	cmdPID := waitPID(t, filepath.Join(dir, "cmd.pid"), 10*time.Second)
	killHelper(t, child)
	if !gone(cmdPID, 5*time.Second) {
		_ = syscall.Kill(cmdPID, syscall.SIGKILL)
		t.Fatalf("process %d outlived the killed caller of Run", cmdPID)
	}
	if _, err := os.Lstat(sock); err != nil {
		t.Errorf("live pipe %s removed by the watchdog: %v", sock, err)
	}
}

// TestRunExecsCommand: the watchdog shell execs the command, so the
// command is the direct child of the caller (signals and the timeout's
// kill reach it, not a shell in between).
func TestRunExecsCommand(t *testing.T) {
	out, err := Run(5*time.Second, "", "/bin/sh", "-c", "echo $PPID")
	if err != nil {
		t.Fatal(err)
	}
	if got := strings.TrimSpace(string(out)); got != strconv.Itoa(os.Getpid()) {
		t.Errorf("command's parent is %s, want the caller %d", got, os.Getpid())
	}
}

// makeStaleSocket leaves a unix socket file at path with no listener, as
// a killed LibreOffice does.
func makeStaleSocket(t *testing.T, path string) {
	t.Helper()
	l, err := net.Listen("unix", path)
	if err != nil {
		t.Fatalf("listen at %s: %v", path, err)
	}
	l.(*net.UnixListener).SetUnlinkOnClose(false)
	if err := l.Close(); err != nil {
		t.Fatal(err)
	}
}

// TestPipeName: the OSL pipe of a profile is named as LibreOffice names
// it: the MD5 of the UTF-16LE UserInstallation URL, each byte in hex
// without a leading zero. The expected name was seen in /tmp while a
// LibreOffice 26.2 soffice --convert-to ran with that profile.
func TestPipeName(t *testing.T) {
	got := pipeName("file:///private/tmp/dd-soffice-pipe-probe/profile")
	want := "OSL_PIPE_" + strconv.Itoa(os.Getuid()) + "_SingleOfficeIPC_ee63e8f7733941b74e7df7ad7b75cbe2"
	if got != want {
		t.Errorf("got %s, want %s", got, want)
	}
}

// TestRealSofficeDiesWithParent: a real LibreOffice conversion whose
// caller is killed with SIGKILL leaves no process of its group and no OSL
// pipe behind. It skips when LibreOffice is absent.
func TestRealSofficeDiesWithParent(t *testing.T) {
	bin := Find(os.Getenv("DD_SOFFICE"), "soffice", DefaultPaths...)
	if bin == "" {
		t.Skip("LibreOffice not found (DD_SOFFICE, PATH, DefaultPaths)")
	}
	dir := t.TempDir()
	src := filepath.Join(dir, "in.txt")
	if err := os.WriteFile(src, bytes.Repeat([]byte("orphan test line\n"), 200000), 0o600); err != nil {
		t.Fatal(err)
	}
	install := "file://" + filepath.Join(dir, "profile")
	child := startHelper(t, dir, bin, "-env:UserInstallation="+install, "--headless", "--norestore", "--nologo",
		"--nodefault", "--nolockcheck", "--convert-to", "pdf", "--outdir", filepath.Join(dir, "out"), src)
	helper := waitPID(t, filepath.Join(dir, "helper.pid"), 30*time.Second)
	// The command is the helper's child; it leads its own process group.
	var group int
	deadline := time.Now().Add(30 * time.Second)
	for group == 0 {
		group = childOf(t, helper)
		if time.Now().After(deadline) {
			t.Fatal("soffice did not start")
		}
		time.Sleep(20 * time.Millisecond)
	}
	// Wait for LibreOffice to make its pipe, so the kill leaves a stale one.
	pipes := pipePaths(install)
	made := ""
	for deadline := time.Now().Add(30 * time.Second); made == "" && time.Now().Before(deadline); time.Sleep(20 * time.Millisecond) {
		for _, p := range pipes {
			if _, err := os.Lstat(p); err == nil {
				made = p
			}
		}
	}
	if made == "" {
		t.Fatalf("LibreOffice made none of the pipes %v", pipes)
	}
	if syscall.Kill(helper, 0) != nil {
		t.Fatal("the helper exited before the kill")
	}
	killHelper(t, child)
	if !gone(-group, 10*time.Second) {
		_ = syscall.Kill(-group, syscall.SIGKILL)
		t.Errorf("process group %d of soffice outlived the killed caller of Run", group)
	}
	for _, p := range pipes {
		if _, err := os.Lstat(p); !errors.Is(err, os.ErrNotExist) {
			_ = os.Remove(p)
			t.Errorf("OSL pipe %s left behind: %v", p, err)
		}
	}
}

// childOf returns the process id of a child of parent, or 0 when it has
// none yet.
func childOf(t *testing.T, parent int) int {
	t.Helper()
	out, err := exec.Command("ps", "-A", "-o", "pid=,ppid=").Output()
	if err != nil {
		t.Fatal(err)
	}
	for line := range strings.SplitSeq(string(out), "\n") {
		f := strings.Fields(line)
		if len(f) == 2 && f[1] == strconv.Itoa(parent) {
			pid, err := strconv.Atoi(f[0])
			if err == nil {
				return pid
			}
		}
	}
	return 0
}

// TestRunKeepsExitStatus: the watchdog execs the command, so Run reports
// the command's own exit status and output.
func TestRunKeepsExitStatus(t *testing.T) {
	out, err := Run(5*time.Second, "", "/bin/sh", "-c", "echo out; exit 3")
	var exit *exec.ExitError
	if !errors.As(err, &exit) || exit.ExitCode() != 3 || strings.TrimSpace(string(out)) != "out" {
		t.Fatalf("got %q, %v; want exit status 3 and output out", out, err)
	}
	if _, err := Run(5*time.Second, "", "no-such-binary-soffice-test"); !errors.Is(err, exec.ErrNotFound) {
		t.Fatalf("got %v, want exec.ErrNotFound", err)
	}
}
