package cli

import (
	"strings"
	"testing"
)

// TestNear checks what is suggested for a name that is no operation.
func TestNear(t *testing.T) {
	names := []string{"object.add", "object.set", "row.insert", "row.delete", "table.insert", "table.format", "range.format", "range.set_validation", "range.delete_validation", "range.set_conditional_format", "comment.add", "comment.reply", "comment.set_status", "revision.accept", "revision.reject", "text.replace", "paragraph.replace"}
	for name, want := range map[string]string{
		"comment.resolve":                    "comment.set_status",
		"comments":                           "comment.add comment.reply comment.set_status",
		"rows.insert":                        "row.insert",
		"insertRow":                          "row.insert",
		"table.insert_row":                   "table.insert row.insert",
		"txt.replace":                        "text.replace paragraph.replace",
		"shape.add":                          "object.add",
		"shape.remove":                       "object.set row.delete object.add range.delete_validation",
		"format_table":                       "table.format",
		"cell.format":                        "range.format range.set_conditional_format",
		"format.set":                         "range.format range.set_conditional_format table.format object.set",
		"validation":                         "range.set_validation range.delete_validation",
		"conditionalformatting":              "range.set_conditional_format",
		"accept":                             "revision.accept",
		"reject_change":                      "revision.reject",
		"replace":                            "text.replace paragraph.replace",
		"glue":                               "",
		"":                                   "",
		"...":                                "",
		"comment." + strings.Repeat("x", 99): "",
	} {
		if got := strings.Join(Near(name, names), " "); got != want {
			t.Errorf("Near(%q) = %q, want %q", name, got, want)
		}
	}
	if got, want := (&Decoder{}).FieldsHint("colour", "w", "color"), "did you mean color? fields: w, color"; got != want {
		t.Errorf("FieldsHint = %q, want %q", got, want)
	}
	if d := distance("kitten", "sitting"); d != 3 {
		t.Errorf("distance = %d, want 3", d)
	}
}
