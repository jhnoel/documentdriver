package cli

import (
	"strings"
	"testing"
)

// TestNear checks what is suggested for a name that is no operation.
func TestNear(t *testing.T) {
	names := []string{"object.add", "object.set", "row.insert", "row.delete", "comment.add", "comment.reply", "comment.set_status", "text.replace"}
	for name, want := range map[string]string{
		"comment.resolve":                    "comment.reply comment.add comment.set_status",
		"comments":                           "comment.add comment.reply comment.set_status",
		"rows.insert":                        "row.insert row.delete",
		"txt.replace":                        "text.replace",
		"shape.add":                          "object.add comment.add",
		"glue":                               "",
		"":                                   "",
		"comment." + strings.Repeat("x", 99): "",
	} {
		if got := strings.Join(Near(name, names), " "); got != want {
			t.Errorf("Near(%q) = %q, want %q", name, got, want)
		}
	}
	if d := distance("kitten", "sitting"); d != 3 {
		t.Errorf("distance = %d, want 3", d)
	}
}
