mod grammars;
mod tokens;

use super::*;
use tokens::{drawn_as, tokens_of};

mod keywords {
    use super::*;

    #[test]
    fn of_rust() {
        assert_eq!(drawn_as("syn-keyword", "fn main() {", "rs"), ["fn"]);
    }

    #[test]
    fn of_typescript() {
        assert_eq!(
            drawn_as("syn-keyword", "const x: number = 42;", "ts"),
            ["const"]
        );
    }

    #[test]
    fn of_tsx() {
        assert_eq!(
            drawn_as("syn-keyword", "export default function App() {}", "tsx"),
            ["export", "default", "function"]
        );
    }

    #[test]
    fn that_are_operators_in_typescript() {
        assert_eq!(
            drawn_as("syn-keyword", "new Repo(); typeof repo;", "ts"),
            ["new", "typeof"]
        );
    }

    #[test]
    fn that_are_operators_in_python() {
        assert_eq!(drawn_as("syn-keyword", "a and not b", "py"), ["and", "not"]);
    }

    #[test]
    fn that_are_operators_in_java() {
        assert_eq!(
            drawn_as("syn-keyword", "a instanceof Repo;", "java"),
            ["instanceof"]
        );
    }

    #[test]
    fn of_a_svelte_block() {
        assert_eq!(
            drawn_as("syn-keyword", "{#if count > 0}", "svelte"),
            ["#if"]
        );
    }
}

mod property_names {
    use super::tokens::stand_out_from_strings;
    use super::*;

    #[test]
    fn in_js() {
        stand_out_from_strings("js");
    }

    #[test]
    fn in_jsx() {
        stand_out_from_strings("jsx");
    }

    #[test]
    fn in_ts() {
        stand_out_from_strings("ts");
    }

    #[test]
    fn in_tsx() {
        stand_out_from_strings("tsx");
    }

    #[test]
    fn quoted_in_json() {
        assert_eq!(
            drawn_as(
                "syn-property",
                r#"{"colors": {"accent": "accent"}}"#,
                "json"
            ),
            ["colors", "accent"]
        );
    }

    #[test]
    fn quoted_in_typescript() {
        let line = r#"const obj = { "accent": "accent", ["dynamic"]: value };"#;

        assert_eq!(drawn_as("syn-property", line, "ts"), ["accent"]);
    }
}

mod function_names {
    use super::*;

    #[test]
    fn the_grammar_does_not_know() {
        assert_eq!(
            drawn_as("syn-function", "await app.teardown();", "ts"),
            ["teardown"]
        );
    }

    #[test]
    fn a_browser_object_shares_in_ts() {
        assert_eq!(
            drawn_as("syn-function", "await app.reset();", "ts"),
            ["reset"]
        );
    }

    #[test]
    fn a_browser_object_shares_in_tsx() {
        assert_eq!(
            drawn_as("syn-function", "await app.reset();", "tsx"),
            ["reset"]
        );
    }

    #[test]
    fn built_into_python() {
        assert_eq!(
            drawn_as("syn-function", "print(total(rows))", "py"),
            ["print", "total"]
        );
    }

    #[test]
    fn are_not_what_a_svelte_directive_is() {
        let line = "<button on:click={increment}>";

        assert_eq!(drawn_as("syn-attribute", line, "svelte"), ["on"]);
    }
}

mod type_names {
    use super::*;

    #[test]
    fn are_what_an_annotation_names() {
        let line = "const rows: Map<string, Repo> = load();";

        assert_eq!(drawn_as("syn-type", line, "ts"), ["Map", "string", "Repo"]);
    }

    #[test]
    fn are_what_an_interface_declares() {
        assert_eq!(drawn_as("syn-type", "interface Repo {}", "ts"), ["Repo"]);
    }

    #[test]
    fn are_what_a_class_declares() {
        assert_eq!(drawn_as("syn-type", "class Repo {}", "ts"), ["Repo"]);
    }

    #[test]
    fn are_what_a_class_extends() {
        assert_eq!(
            drawn_as("syn-type", "class Repo extends Base {}", "ts"),
            ["Repo", "Base"]
        );
    }

    #[test]
    fn are_what_a_rust_struct_declares() {
        assert_eq!(drawn_as("syn-type", "struct Repo;", "rs"), ["Repo"]);
    }

    #[test]
    fn are_what_a_rust_enum_declares() {
        assert_eq!(drawn_as("syn-type", "enum Kind {}", "rs"), ["Kind"]);
    }

    #[test]
    fn are_what_a_rust_trait_declares() {
        assert_eq!(drawn_as("syn-type", "trait Load {}", "rs"), ["Load"]);
    }

    #[test]
    fn are_what_a_rust_impl_is_for() {
        assert_eq!(drawn_as("syn-type", "impl Repo {}", "rs"), ["Repo"]);
    }

    #[test]
    fn are_the_same_in_go_whether_built_in_or_not() {
        let line = "func load(id string, repo Repo) {}";

        assert_eq!(drawn_as("syn-type", line, "go"), ["string", "Repo"]);
    }

    #[test]
    fn are_not_css_properties() {
        let line = "a { color: red; --size: 1px; -webkit-mask: none; }";

        assert_eq!(drawn_as("syn-type", line, "css"), Vec::<&str>::new());
    }

    #[test]
    fn are_not_objects_node_provides() {
        assert_eq!(
            drawn_as("syn-type", "module.exports = load;", "js"),
            Vec::<&str>::new()
        );
    }
}

mod regular_expressions {
    use super::*;

    #[test]
    fn are_not_strings() {
        let line = r"const word = /a[b-z]\d/;";

        assert_eq!(
            drawn_as("syn-regexp", line, "ts"),
            [" ", "a", "[", "b-z", "]", r"\d"]
        );
        assert_eq!(drawn_as("syn-string", line, "ts"), Vec::<&str>::new());
    }

    #[test]
    fn stand_out_in_a_python_raw_string() {
        let line = r#"re.compile(r"a\d")"#;

        assert_eq!(drawn_as("syn-regexp", line, "py"), ["a", r"\d"]);
    }

    #[test]
    fn show_what_they_escape() {
        assert_eq!(
            drawn_as("syn-escape", r"const path = /a\/b/;", "js"),
            [r"\/"]
        );
    }
}

mod escapes {
    use super::*;

    #[test]
    fn stand_out_from_their_string_in_typescript() {
        let line = r#"const row = "a\tb";"#;

        assert_eq!(drawn_as("syn-escape", line, "ts"), [r"\t"]);
        assert_eq!(drawn_as("syn-string", line, "ts"), ["a", "b"]);
    }

    #[test]
    fn stand_out_from_their_string_in_rust() {
        assert_eq!(drawn_as("syn-escape", r#"let row = "a\n";"#, "rs"), [r"\n"]);
    }
}

mod other_tokens {
    use super::*;

    #[test]
    fn are_css_colors_drawn_as_strings() {
        assert_eq!(
            drawn_as("syn-string", "a { color: #ff00aa; }", "css"),
            ["#", "ff00aa"]
        );
    }

    #[test]
    fn are_comments() {
        assert_eq!(drawn_as("syn-comment", "x; // why", "ts"), ["//", " why"]);
    }

    #[test]
    fn are_numbers() {
        assert_eq!(drawn_as("syn-number", "let x = 42;", "rs"), ["42"]);
    }

    #[test]
    fn are_variables() {
        assert_eq!(drawn_as("syn-variable", "count;", "ts"), ["count"]);
    }

    #[test]
    fn are_the_braces_of_an_interpolation() {
        assert_eq!(
            drawn_as("syn-punctuation", "<p>{label}</p>", "svelte"),
            ["{", "}"]
        );
    }

    #[test]
    fn are_plain_when_they_are_operators() {
        assert_eq!(tokens_of("=", "ts"), []);
    }
}

mod a_line_too_long_to_colour {
    use super::tokens::comment_of;
    use super::*;

    #[test]
    fn has_no_tokens() {
        assert_eq!(tokens_of(&comment_of(MAX_LINE_BYTES + 1), "ts"), []);
    }

    #[test]
    fn is_longer_than_the_limit() {
        assert_ne!(tokens_of(&comment_of(MAX_LINE_BYTES), "ts"), []);
    }

    #[test]
    fn leaves_the_next_line_as_if_it_were_not_there() {
        let mut highlighter = FileName("a.ts").highlighter().expect("ts has a grammar");
        highlight_line_with(&mut highlighter, &comment_of(MAX_LINE_BYTES + 1));

        let tokens = highlight_line_with(&mut highlighter, "return;");

        assert_eq!(tokens[0].scope, "syn-keyword");
    }
}

mod a_language_a_fence_names {
    use super::*;

    #[test]
    fn has_a_highlighter() {
        let mut highlighter = create_highlighter_by_token("rust").expect("rust has a grammar");

        let tokens = highlight_line_with(&mut highlighter, "fn main() {");

        assert_eq!(tokens[0].scope, "syn-keyword");
    }

    #[test]
    fn has_none_when_no_grammar_knows_it() {
        assert!(create_highlighter_by_token("notalang999").is_none());
    }

    #[test]
    fn has_none_for_markdown() {
        assert!(
            MARKDOWN_GRAMMAR_NAMES
                .map(create_highlighter_by_token)
                .iter()
                .all(Option::is_none)
        );
    }
}

mod a_file_name {
    use super::grammars::grammar_of;
    use super::*;

    #[test]
    fn no_grammar_knows_has_no_highlighter() {
        assert!(FileName("a.xyz999").highlighter().is_none());
        assert!(!FileName("a.xyz999").has_highlighter());
    }

    #[test]
    fn takes_the_grammar_of_what_follows_its_last_dot() {
        assert_eq!(grammar_of("src/lib/types.test.ts"), Some("TypeScript"));
    }

    #[test]
    fn takes_a_grammar_that_names_the_whole_file() {
        assert_eq!(grammar_of("build/Dockerfile"), Some("Dockerfile"));
    }

    #[test]
    fn takes_the_grammar_of_the_whole_name_before_the_extensions() {
        assert_eq!(grammar_of("CMakeLists.txt"), Some("CMake"));
    }

    #[test]
    fn has_an_extension_in_any_letter_case() {
        assert!(FileName("INDEX.HTML").has_extension_in(&["html"]));
    }

    #[test]
    fn of_markdown_has_no_highlighter() {
        assert!(
            MARKDOWN_GRAMMAR_NAMES
                .map(|extension| FileName(&format!("a.{extension}")).highlighter())
                .iter()
                .all(Option::is_none)
        );
    }

    #[test]
    fn of_markdown_in_capitals_has_no_highlighter() {
        assert!(FileName("README.MD").highlighter().is_none());
    }
}

mod merged_spans_of_real_grammar_output {
    use super::tokens::cover_each_line_of;

    #[test]
    fn cover_svelte() {
        cover_each_line_of(
            r#"<script lang="ts">
  let doubled = $derived(count * 2);
</script>

{#if count > 0}
  <button on:click={increment} class="btn">{label}: {doubled}</button>
{/if}"#,
            "svelte",
        );
    }

    #[test]
    fn cover_tsx() {
        cover_each_line_of(
            r#"export function Counter({ initial }: Props): JSX.Element {
  const [n, setN] = useState<number>(initial);
  return <div className="c" onClick={() => setN(n + 1)}>{n}</div>;
}"#,
            "tsx",
        );
    }
}
