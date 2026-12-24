package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

// TestServe talks to the tool as an agent does. A shell script stands in for
// the program.
func TestServe(t *testing.T) {
	in := strings.Join([]string{
		`{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}`,
		`{"jsonrpc":"2.0","method":"notifications/initialized"}`,
		`{"jsonrpc":"2.0","id":2,"method":"tools/list"}`,
		`{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"documentdriver","arguments":{"args":["$(id)","; ls"],"stdin":"plan"}}}`,
		`{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"Bash","arguments":{}}}`,
	}, "\n")
	var out bytes.Buffer
	script := `printf '%s|' "$@"; cat; echo oops >&2; exit 3`
	if err := serve([]string{"/bin/sh", "-c", script, "program"}, strings.NewReader(in), &out); err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(strings.TrimSpace(out.String()), "\n")
	if len(lines) != 4 {
		t.Fatalf("%d answers, want 4: %s", len(lines), out.String())
	}
	var list struct {
		Result struct {
			Tools []struct {
				Name string `json:"name"`
			} `json:"tools"`
		} `json:"result"`
	}
	if err := json.Unmarshal([]byte(lines[1]), &list); err != nil || len(list.Result.Tools) != 1 || list.Result.Tools[0].Name != toolName {
		t.Errorf("tools %s, %v: want the one", lines[1], err)
	}
	var call struct {
		Result struct {
			Content []struct {
				Text string `json:"text"`
			} `json:"content"`
			IsError bool `json:"isError"`
		} `json:"result"`
	}
	if err := json.Unmarshal([]byte(lines[2]), &call); err != nil {
		t.Fatal(err)
	}
	if want := "$(id)|; ls|planoops\n\nexit status 3"; !call.Result.IsError || call.Result.Content[0].Text != want {
		t.Errorf("call: %q, want %q and an error", call.Result.Content[0].Text, want)
	}
	if !strings.Contains(lines[3], `"error"`) {
		t.Errorf("another tool is answered: %s", lines[3])
	}
}

// TestTrials checks the agent's command, that nothing starts unasked, the
// limits, and a trial with a script in the agent's place.
func TestTrials(t *testing.T) {
	b := testBench(t)
	tasks, err := loadTasks("office")
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(t.TempDir(), "results")
	agent := filepath.Join(t.TempDir(), "agent")
	if err := os.WriteFile(agent, []byte("#!/bin/sh\ncat\nls -A\ncp in.xlsx out.xlsx\n"), 0o700); err != nil { //nolint:gosec // G306: a script
		t.Fatal(err)
	}
	flags := []string{"-wasm", "x.wasm", "-out", out, "-claude", agent, "-tasks", "xlsx-price"}
	start := func(more ...string) (string, error) {
		s, err := parseTrials(b.program, append(slices.Clone(flags), more...))
		if err != nil {
			return "", err
		}
		var w bytes.Buffer
		err = s.run(b, tasks, &w)
		return w.String(), err
	}
	printed, err := start()
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{`"--tools" ""`, `"--strict-mcp-config"`, `"--allowedTools" "mcp__files__documentdriver"`, `"--permission-mode" "dontAsk"`, `"--setting-sources" ""`, `"--max-budget-usd" "0.50"`} {
		if !strings.Contains(printed, want) {
			t.Errorf("the command lacks %s: %s", want, printed)
		}
	}
	if _, err := os.Stat(out); !os.IsNotExist(err) {
		t.Errorf("without -start there are results: %v", err)
	}
	if _, err := start("-start", "-tasks", "*"); err == nil {
		t.Error("44 trials start with a limit of 24")
	}
	if _, err := start("-most", "301"); err == nil {
		t.Error("the limit goes past its own")
	}
	result, err := start("-start")
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(result, `"pass":false`) || !strings.Contains(result, `"status":"ok"`) || !strings.Contains(result, "C3") {
		t.Errorf("an unchanged copy is graded %s", result)
	}
	log, err := os.ReadFile(filepath.Join(out, "xlsx-price.haiku.1", "transcript.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	if text := string(log); !strings.HasPrefix(text, "Ink now costs 32.50.") || !strings.HasSuffix(text, "directory and change nothing else in it.\nin.xlsx\n") {
		t.Errorf("the agent sees %q", text)
	}
}
