package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os/exec"
	"time"
)

// toolName is the one tool a trial agent has.
const toolName = "documentdriver"

// callLimit is how long one run of the program may take.
const callLimit = 30 * time.Second

// answerLimit is how much of an output stream the agent is shown.
const answerLimit = 200_000

// tool describes the tool. It says nothing of how to use the program: that
// is what the trials watch.
var tool = map[string]any{
	"name":        toolName,
	"description": "Runs the documentdriver program in the directory that holds your files, and returns what it prints. This is the only way to see or change the files.",
	"inputSchema": map[string]any{
		"type": "object",
		"properties": map[string]any{
			"args":  map[string]any{"type": "array", "items": map[string]any{"type": "string"}, "description": "The command line arguments, one string each."},
			"stdin": map[string]any{"type": "string", "description": "Text for its standard input, when an argument is - for it."},
		},
		"required":             []string{"args"},
		"additionalProperties": false,
	},
}

// message is a JSON-RPC message of the Model Context Protocol.
type message struct {
	ID     json.RawMessage `json:"id,omitempty"`
	Method string          `json:"method"`
	Params struct {
		Name            string `json:"name"`
		ProtocolVersion string `json:"protocolVersion"`
		Arguments       struct {
			Args  []string `json:"args"`
			Stdin string   `json:"stdin"`
		} `json:"arguments"`
	} `json:"params"`
}

// serve answers the Model Context Protocol on in and out with the one tool,
// until in ends. command is the program and its first arguments; those of a
// call follow them.
func serve(command []string, in io.Reader, out io.Writer) error {
	lines := bufio.NewReader(in)
	w := json.NewEncoder(out)
	for {
		line, err := lines.ReadBytes('\n')
		if len(bytes.TrimSpace(line)) > 0 {
			var m message
			if err := json.Unmarshal(line, &m); err != nil {
				return fmt.Errorf("read a message: %w", err)
			}
			if m.ID != nil { // A notification has none, and no answer.
				if err := w.Encode(answer(command, m)); err != nil {
					return fmt.Errorf("answer: %w", err)
				}
			}
		}
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return fmt.Errorf("read a message: %w", err)
		}
	}
}

// answer returns the answer to a request.
func answer(command []string, m message) map[string]any {
	a := map[string]any{"jsonrpc": "2.0", "id": m.ID}
	switch {
	case m.Method == "initialize":
		a["result"] = map[string]any{
			"protocolVersion": m.Params.ProtocolVersion,
			"capabilities":    map[string]any{"tools": map[string]any{}},
			"serverInfo":      map[string]any{"name": "agentbench", "version": "1"},
		}
	case m.Method == "ping":
		a["result"] = map[string]any{}
	case m.Method == "tools/list":
		a["result"] = map[string]any{"tools": []any{tool}}
	case m.Method == "tools/call" && m.Params.Name == toolName:
		text, failed := runProgram(command, m.Params.Arguments.Args, m.Params.Arguments.Stdin)
		a["result"] = map[string]any{"content": []any{map[string]any{"type": "text", "text": text}}, "isError": failed}
	default:
		a["error"] = map[string]any{"code": -32601, "message": "there is no " + m.Method + " " + m.Params.Name}
	}
	return a
}

// runProgram runs the program and returns what it printed and whether it
// failed.
func runProgram(command, args []string, stdin string) (string, bool) {
	ctx, cancel := context.WithTimeout(context.Background(), callLimit)
	defer cancel()
	all := append(append([]string{}, command[1:]...), args...)
	c := exec.CommandContext(ctx, command[0], all...) //nolint:gosec // G204: the sandboxed program; its arguments go to no shell
	c.Env = []string{}
	c.Stdin = bytes.NewReader([]byte(stdin))
	var out, fault bytes.Buffer
	c.Stdout, c.Stderr = &out, &fault
	err := c.Run()
	text := cut(out.String())
	if fault.Len() > 0 {
		text += cut(fault.String())
	}
	if ctx.Err() != nil {
		text += "\nstopped after " + callLimit.String()
	}
	if err != nil {
		text += "\n" + err.Error()
	}
	return text, err != nil
}

// cut shortens a long output and says so.
func cut(s string) string {
	if len(s) <= answerLimit {
		return s
	}
	return fmt.Sprintf("%s\n[%d more bytes not shown]", s[:answerLimit], len(s)-answerLimit)
}
