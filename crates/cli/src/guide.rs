//! What a format's help says beyond its commands: how to work with it. The
//! skill of the format (skills/, by crates/sdkgen) is the same text.
use crate::{PROGRAM_NAME, spell};

/// How an agent gets a document of one format changed.
#[derive(Clone, Default)]
pub struct Guide {
    /// When to use the program, for someone who has not read anything of it.
    pub when: &'static str,
    /// What reading the document shows; "" is "shows the document and the
    /// address of everything in it."
    pub reading: &'static str,
    /// What an address looks like, and which command shows it.
    pub addresses: &'static str,
    /// A plan with the settings most plans of the format need and without its
    /// operations; "" is one that needs none.
    pub plan: &'static str,
    /// What people ask for, and the operations or commands that do it.
    pub tasks: &'static [(&'static str, &'static [&'static str])],
    /// Commands and plans to copy.
    pub examples: &'static [Example],
    /// What is easily got wrong, and what is right.
    pub mistakes: &'static [&'static str],
}

/// A plan to copy, with the commands around it.
#[derive(Clone, Copy)]
pub struct Example {
    /// What it does.
    pub title: &'static str,
    /// The commands, without the program and the format.
    pub commands: &'static [&'static str],
    /// The plan, plan.json in the commands.
    pub plan: &'static str,
}

impl Guide {
    /// How a plan of the format looks.
    pub(crate) fn sketch(&self) -> &'static str {
        match self.plan {
            "" => "{\"ops\": [...]}",
            plan => plan,
        }
    }

    /// The guide as text for the format named tool, whose document files
    /// have the extension tool. An empty guide has none.
    pub(crate) fn text(&self, tool: &str) -> String {
        if self.tasks.is_empty() {
            return String::new();
        }
        let say = |rest: &str| spell(tool, rest);
        let mut b = format!(
            "\nHow to work:\n\
             \x20 1. {}\n\
             \x20    {}\n\
             \x20 2. Write plan.json, the operations in order:\n\
             \x20    {}\n\
             \x20    One plan can hold every change; an operation that makes something\n\
             \x20    names it with \"as\", and later ones write $name for it.\n\
             \x20 3. {}\n\
             \x20    checks the plan and shows what it would change. An error names the\n\
             \x20    field at fault (ops[2].at) and what it takes.\n\
             \x20 4. {}\n\
             \x20    writes the result. Without -o the document is replaced.\n\
             \x20 5. The result's changed shows each thing as it is now, and hazards what is\n\
             \x20    wrong with the document. Compare them with what was asked.\n\
             \n{}\n\nWhat was asked, and what does it:\n",
            say(&format!("read in.{tool}")),
            match self.reading {
                "" => "shows the document and the address of everything in it.",
                reading => reading,
            },
            self.sketch(),
            say(&format!("apply in.{tool} plan.json --dry-run")),
            say(&format!("apply in.{tool} plan.json -o out.{tool}")),
            self.addresses,
        );
        let width = self.tasks.iter().map(|t| t.0.len()).max().unwrap_or(0);
        for (asked, with) in self.tasks {
            b += &format!("  {asked:<width$}  {}\n", with.join(", "));
        }
        for e in self.examples {
            b += &format!("\nExample: {}\n", e.title);
            for c in e.commands {
                b += &format!("  {}\n", say(c));
            }
            b += &format!("with this plan.json:\n{}\n", indented(e.plan));
        }
        b += "\nEasily got wrong:\n";
        for m in self.mistakes {
            b += &format!("  - {}\n", m.replace('\n', "\n    "));
        }
        b += &format!(
            "\nWhere to go next:\n  {:<w$}  every operation with its fields, one line each\n  {:<w$}  one operation: its fields and what it refuses\n  {:<w$}  one command and its flags\n",
            say("help ops"),
            say("help <op>"),
            say("help <command>"),
            w = say("help <command>").len(),
        );
        b
    }

    /// The front matter of the format's skill: its name and when to use it.
    pub fn front_matter(&self, tool: &str) -> String {
        format!(
            "---\nname: {tool}\ndescription: \"{} Uses the {PROGRAM_NAME} program.\"\n---\n",
            self.when
        )
    }
}

/// The lines of text, two spaces in.
fn indented(text: &str) -> String {
    let lines: Vec<String> = text.trim().lines().map(|l| format!("  {l}")).collect();
    lines.join("\n")
}
