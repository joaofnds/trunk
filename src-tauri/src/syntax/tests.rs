use super::*;

fn tokens_of(line: &str, extension: &str) -> Vec<SyntaxToken> {
    let mut highlighter = Extension(extension)
        .highlighter()
        .expect("a grammar covers the extension");

    highlight_line_with(&mut highlighter, line)
}

fn drawn_as<'line>(scope: &str, line: &'line str, extension: &str) -> Vec<&'line str> {
    tokens_of(line, extension)
        .iter()
        .filter(|token| token.scope == scope)
        .map(|token| &line[token.start as usize..token.end as usize])
        .collect()
}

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
    fn of_a_svelte_block() {
        assert_eq!(
            drawn_as("syn-keyword", "{#if count > 0}", "svelte"),
            ["#if"]
        );
    }
}

mod property_names {
    use super::*;

    const LINE: &str = r#"const style = { colors: { accent: "accent", fontSize: 15 }, [field]: source.value }; // accent"#;

    fn stand_out_from_strings(extension: &str) {
        assert_eq!(
            drawn_as("syn-property", LINE, extension),
            ["colors", "accent", "fontSize", "value"]
        );
        assert_eq!(drawn_as("syn-string", LINE, extension), ["accent"]);
    }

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

mod a_line_too_long_to_colour {
    use super::*;

    fn comment_of(length: usize) -> String {
        format!("/*{}", "x".repeat(length - 2))
    }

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
        let mut highlighter = Extension("ts").highlighter().expect("ts has a grammar");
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

mod an_extension {
    use super::*;

    #[test]
    fn no_grammar_knows_has_no_highlighter() {
        assert!(Extension("xyz999").highlighter().is_none());
        assert!(!Extension("xyz999").has_highlighter());
    }

    #[test]
    fn of_markdown_has_no_highlighter() {
        assert!(
            MARKDOWN_GRAMMAR_NAMES
                .map(|name| Extension(name).highlighter())
                .iter()
                .all(Option::is_none)
        );
    }

    #[test]
    fn of_markdown_in_capitals_has_no_highlighter() {
        assert!(Extension("MD").highlighter().is_none());
    }

    #[test]
    fn is_what_follows_the_last_dot_of_a_file_name() {
        assert_eq!(Extension::of("src/lib/types.test.ts"), Extension("ts"));
    }

    #[test]
    fn is_empty_for_a_name_without_one() {
        assert_eq!(Extension::of("noext"), Extension(""));
    }
}

mod merged_spans_of_real_grammar_output {
    use super::*;

    fn cover_each_line_of(snippet: &str, extension: &str) {
        let mut highlighter = Extension(extension)
            .highlighter()
            .expect("a grammar covers the extension");
        for line in snippet.lines().filter(|line| !line.is_empty()) {
            let tokens = highlight_line_with(&mut highlighter, line);
            let length = u32::try_from(line.len()).expect("a short line");
            let merged = merge_spans(&tokens, &[], length);

            let edges: Vec<_> = merged.iter().map(|span| span.end).collect();
            let starts: Vec<_> = merged.iter().map(|span| span.start).collect();
            let expected: Vec<_> = std::iter::once(0)
                .chain(edges[..edges.len() - 1].iter().copied())
                .collect();

            assert_eq!(starts, expected, "{line:?} has a gap or an overlap");
            assert_eq!(edges.last(), Some(&length), "{line:?} is cut short");
        }
    }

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
