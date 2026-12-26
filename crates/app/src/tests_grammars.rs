//! Every language of grammars.rs, on a piece cut from the middle of a file, as changes are.

use crate::highlight::Token::{self, *};
use crate::tests_parsing::{at, change};

/// What is wrong with the colours of this text, if anything.
fn check(path: &str, text: &str, wanted: &[(&str, Token)]) -> Vec<String> {
    let lines: Vec<_> = text.lines().map(|l| ('+', l)).collect();
    let change = change(&lines);
    let found = |word: &str| {
        let line = lines.iter().position(|(_, l)| l.contains(word)).unwrap();
        at(path, &change, line, word)
    };
    let wrong = wanted.iter().filter(|(word, token)| found(word) != *token);
    wrong.map(|(word, token)| format!("{path}: {word} should be {token:?}, is {:?}", found(word))).collect()
}

#[test]
fn every_added_language_is_read() {
    let mut wrong = Vec::new();
    wrong.extend(check(
        "a.java",
        "      return missing(\"no\"); // why\n    }\n  }\n\n  public int count(Request req) {\n    return 3;",
        &[("return", Keyword), ("missing", Call), ("no", Text), ("// why", Remark), ("Request", Type), ("3", Number)],
    ));
    wrong.extend(check(
        "a.go",
        "        return fmt.Errorf(\"no\", 3) // why\n    }\n}\n\nfunc (s *Store) Take(id string) error {\n    s.count = len(id)",
        &[("Errorf", Call), ("Take", Call), ("Store", Type), ("func", Keyword), ("count", Plain), ("len", Call)],
    ));
    wrong.extend(check(
        "a.lua",
        "    return print(\"no\", 3) -- why\n  end\nend\n\nlocal function take(id)\n  local t = { a = nil }\nend",
        &[("print", Call), ("end", Keyword), ("function", Keyword), ("take", Call), ("{", Plain), ("-- why", Remark)],
    ));
    wrong.extend(check(
        "a.py",
        "        if not user:\n            return missing(\"no\", 3)  # why\n\n    def take(self, id: str) -> Store:",
        &[("if", Keyword), ("not", Keyword), ("missing", Call), ("def", Keyword), ("take", Call), ("str", Type)],
    ));
    wrong.extend(check(
        "a.c",
        "        return fail(\"no\", 3); // why\n    }\n}\n\nstatic int take(struct user *u) {",
        &[("return", Keyword), ("fail", Call), ("no", Text), ("static", Keyword), ("int", Type), ("take", Call)],
    ));
    wrong.extend(check(
        "a.php",
        "            return missing(\"no\", 3); // why\n        }\n    }\n\n    public function take(string $id): int {\n    }",
        &[("return", Keyword), ("missing", Call), ("// why", Remark), ("public", Keyword), ("string", Type)],
    ));
    wrong.extend(check(
        "b.php",
        "<?php\nfunction go() { return 3; }",
        &[("function", Keyword), ("go", Call), ("3", Number)],
    ));
    wrong.extend(check(
        "a.sh",
        "    echo \"no $user\" # why\n  fi\n}\n\ntake() {\n  if true; then go; fi",
        &[("echo", Call), ("no", Text), ("# why", Remark), ("take", Call), ("if", Keyword)],
    ));
    wrong.extend(check(
        "a.json",
        "    \"name\": \"no\",\n    \"count\": 3,\n    \"on\": true\n  },",
        &[("\"name", Call), ("\"no", Text), ("3", Number), ("true", Number)],
    ));
    wrong.extend(check(
        "a.toml",
        "name = \"no\" # why\n\n[deps]\non = true",
        &[("name", Call), ("\"no", Text), ("# why", Remark), ("deps", Type), ("true", Number)],
    ));
    wrong.extend(check(
        "a.yaml",
        "    name: \"no\" # why\n    count: 3\n    on: true",
        &[("name", Call), ("\"no", Text), ("# why", Remark), ("3", Number)],
    ));
    wrong.extend(check(
        "a.html",
        "    <a class=\"x\">Go</a>\n  </div>\n  <!-- why -->\n  <script>const a = 3;</script>",
        &[("a class", Type), ("Go", Plain), ("x", Text), ("<!-- why", Remark), ("const", Keyword)],
    ));
    wrong.extend(check(
        "a.css",
        "  color: #fff;\n}\n\n.card > a:hover {\n  margin: 3px; /* why */",
        &[("margin", Call), ("card", Call), ("3", Number), ("/* why", Remark)],
    ));
    // Values of a list are not keys.
    wrong.extend(check("b.json", "    \"x\",\n  ],\n  \"c\": 1", &[("\"x", Text), ("\"c", Call)]));
    assert!(wrong.is_empty(), "{wrong:#?}");
}
