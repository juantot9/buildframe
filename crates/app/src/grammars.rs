//! The languages tree-sitter reads besides the ones OpenTUI brings. Each is prepared the first time it is shown.
//! To add one: its `tree-sitter-*` crate, a line here, and a line in tests_grammars.rs.

use opentui::syntax::{Grammar, register_lazy};
use std::sync::Once;

/// When two rules name the same word, the last one wins. Go's own rules end with the general names.
const GO: &str = "
(call_expression function: (identifier) @function)
(call_expression function: (selector_expression field: (field_identifier) @function.method))
(function_declaration name: (identifier) @function)
(method_declaration name: (field_identifier) @function.method)
";
/// JSON's own rules end with "any string". A piece may lack the braces that make its lines pairs.
const JSON: &str = r#"
(pair key: (string) @string.special.key)
((string) @string.special.key . (ERROR . ":"))
"#;
/// TOML's own rules name the whole line, not its key.
const TOML: &str = "(pair [(bare_key) @property (dotted_key (bare_key) @property)])";
/// In a piece without its start, a word that closes a block belongs to nothing, or is read as a name.
const LUA: &str = r#"
["do" "else" "elseif" "end" "then" "until"] @keyword
((identifier) @keyword (#any-of? @keyword "do" "else" "elseif" "end" "then" "until"))
"#;
/// Words that Python's own rules call operators.
const PYTHON: &str = r#"["and" "in" "is" "not" "or" "is not" "not in"] @keyword"#;

pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let add = |filetype: &str, language: fn() -> Grammar| {
            register_lazy(filetype, move || language().compile().ok());
        };
        add("bash", || Grammar::new(tree_sitter_bash::LANGUAGE, tree_sitter_bash::HIGHLIGHT_QUERY));
        add("c", || Grammar::new(tree_sitter_c::LANGUAGE, tree_sitter_c::HIGHLIGHT_QUERY));
        add("css", || Grammar::new(tree_sitter_css::LANGUAGE, tree_sitter_css::HIGHLIGHTS_QUERY));
        add("go", || Grammar::new(tree_sitter_go::LANGUAGE, [tree_sitter_go::HIGHLIGHTS_QUERY, GO].concat()));
        add("html", || {
            use tree_sitter_html as html;
            Grammar::new(html::LANGUAGE, html::HIGHLIGHTS_QUERY).injections(html::INJECTIONS_QUERY)
        });
        add("java", || Grammar::new(tree_sitter_java::LANGUAGE, tree_sitter_java::HIGHLIGHTS_QUERY));
        add("json", || Grammar::new(tree_sitter_json::LANGUAGE, [tree_sitter_json::HIGHLIGHTS_QUERY, JSON].concat()));
        add("lua", || Grammar::new(tree_sitter_lua::LANGUAGE, [tree_sitter_lua::HIGHLIGHTS_QUERY, LUA].concat()));
        // A change seldom has the opening tag, without which the other PHP grammar sees only text.
        add("php", || Grammar::new(tree_sitter_php::LANGUAGE_PHP_ONLY, tree_sitter_php::HIGHLIGHTS_QUERY));
        add("python", || {
            Grammar::new(tree_sitter_python::LANGUAGE, [tree_sitter_python::HIGHLIGHTS_QUERY, PYTHON].concat())
        });
        add("toml", || {
            Grammar::new(tree_sitter_toml_ng::LANGUAGE, [tree_sitter_toml_ng::HIGHLIGHTS_QUERY, TOML].concat())
        });
        add("yaml", || Grammar::new(tree_sitter_yaml::LANGUAGE, tree_sitter_yaml::HIGHLIGHTS_QUERY));
    });
}
