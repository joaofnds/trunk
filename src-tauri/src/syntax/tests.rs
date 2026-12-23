use super::*;

#[test]
fn highlight_rust_produces_tokens() {
    let tokens = highlight_line_tokens("fn main() {", "rs");
    assert!(!tokens.is_empty(), "Rust code should produce syntax tokens");
    // "fn" is a keyword
    let has_keyword = tokens.iter().any(|t| t.scope == "syn-keyword");
    assert!(
        has_keyword,
        "Rust 'fn' should be highlighted as syn-keyword"
    );
}

#[test]
fn highlighter_by_token_resolves_known_language() {
    let mut hl = create_highlighter_by_token("rust").expect("rust token should resolve");
    let tokens = highlight_line_with(&mut hl, "fn main() {");
    assert!(
        tokens.iter().any(|t| t.scope == "syn-keyword"),
        "'fn' should highlight as syn-keyword via the language token"
    );
}

#[test]
fn highlighter_by_token_returns_none_for_garbage() {
    assert!(create_highlighter_by_token("notalang999").is_none());
}

#[test]
fn create_highlighter_refuses_markdown() {
    for ext in ["md", "mdown", "markdown", "markdn"] {
        assert!(
            create_highlighter(ext).is_none(),
            "markdown extension {ext:?} must not build a highlighter"
        );
    }
    // Load-bearing: extension_from_path returns raw case, grammar resolution is
    // case-insensitive — MD must be refused too or README.MD slips past.
    assert!(
        create_highlighter("MD").is_none(),
        "uppercase MD must be refused (lowercasing guard)"
    );
}

#[test]
fn create_highlighter_by_token_refuses_markdown() {
    for token in ["md", "mdown", "markdown", "markdn"] {
        assert!(
            create_highlighter_by_token(token).is_none(),
            "markdown token {token:?} must not build a highlighter"
        );
    }
}

#[test]
fn highlight_unknown_extension_produces_no_tokens() {
    let tokens = highlight_line_tokens("some content here", "xyz999");
    assert!(
        tokens.is_empty(),
        "Unknown extension should produce no syntax tokens"
    );
}

#[test]
fn extension_from_path_extracts_correctly() {
    assert_eq!(extension_from_path("main.rs"), "rs");
    assert_eq!(extension_from_path("src/lib/types.ts"), "ts");
    assert_eq!(extension_from_path("data.json"), "json");
    assert_eq!(extension_from_path("noext"), "");
    assert_eq!(extension_from_path(""), "");
}

fn property_names(line: &str, ext: &str) -> Vec<String> {
    highlight_line_tokens(line, ext)
        .iter()
        .filter(|token| token.scope == "syn-property")
        .map(|token| line[token.start as usize..token.end as usize].to_owned())
        .collect()
}

#[test]
fn javascript_and_typescript_color_object_keys_and_member_names() {
    let line = r#"const style = { colors: { accent: "accent", fontSize: 15 }, [field]: source.value }; // accent"#;
    for ext in ["js", "jsx", "ts", "tsx"] {
        assert_eq!(
            property_names(line, ext),
            ["colors", "accent", "fontSize", "value"],
            "{ext} property names"
        );
        let tokens = highlight_line_tokens(line, ext);
        assert!(tokens.iter().any(
            |t| t.scope == "syn-string" && &line[t.start as usize..t.end as usize] == "accent"
        ));
        assert!(tokens.iter().any(|t| t.scope == "syn-comment"));
    }
}

#[test]
fn json_and_typescript_distinguish_quoted_keys_from_string_values() {
    assert_eq!(
        property_names(r#"{"colors": {"accent": "accent"}}"#, "json"),
        ["colors", "accent"]
    );
    assert_eq!(
        property_names(
            r#"const obj = { "accent": "accent", ["dynamic"]: value };"#,
            "ts"
        ),
        ["accent"]
    );
}

#[test]
fn highlight_typescript_produces_tokens() {
    let tokens = highlight_line_tokens("const x: number = 42;", "ts");
    assert!(!tokens.is_empty(), "TypeScript should produce tokens");
    let has_keyword = tokens.iter().any(|t| t.scope == "syn-keyword");
    assert!(has_keyword, "'const' should be highlighted as syn-keyword");
}

#[test]
fn highlight_tsx_produces_tokens() {
    assert!(can_highlight_extension("tsx"));
    let tokens = highlight_line_tokens("export default function App() {}", "tsx");
    assert!(!tokens.is_empty(), "TSX should produce tokens");
}

#[test]
fn highlight_svelte_produces_tokens() {
    assert!(can_highlight_extension("svelte"));
    // `#if` is a Svelte block keyword — the real grammar tokenizes it, where
    // the old JS fallback swallowed the whole `{#if …}` into one flat token.
    let tokens = highlight_line_tokens("{#if count > 0}", "svelte");
    assert!(!tokens.is_empty(), "Svelte should produce tokens");
    let has_keyword = tokens.iter().any(|t| t.scope == "syn-keyword");
    assert!(
        has_keyword,
        "Svelte '#if' should be highlighted as syn-keyword"
    );
}

// two-face tokenizes multi-char tokens (`</`, `:`, `{`) differently than the
// JS grammar; this guards that highlight_line_with's byte-offset accounting
// still yields gapless, non-overlapping coverage of 0..content_len after the
// merge. Real grammar output, not synthetic tokens.
fn assert_full_coverage(snippet: &str, extension: &str) {
    let mut hl = create_highlighter(extension)
        .unwrap_or_else(|| panic!("two-face should resolve .{extension}"));
    for line in snippet.split('\n') {
        if line.is_empty() {
            continue;
        }
        let tokens = highlight_line_with(&mut hl, line);
        let content_len = u32::try_from(line.len()).unwrap_or(u32::MAX);
        let merged = merge_spans(&tokens, &[], content_len);

        assert_eq!(
            merged.first().unwrap().start,
            0,
            "line {line:?} not covered from 0"
        );
        assert_eq!(
            merged.last().unwrap().end,
            content_len,
            "line {line:?} not covered to end"
        );
        for w in merged.windows(2) {
            assert_eq!(
                w[0].end, w[1].start,
                "gap or overlap in merged spans for line {line:?}"
            );
        }
    }
}

#[test]
fn merged_spans_cover_real_svelte_output() {
    let svelte = "<script lang=\"ts\">\n  let doubled = $derived(count * 2);\n</script>\n\n{#if count > 0}\n  <button on:click={increment} class=\"btn\">{label}: {doubled}</button>\n{/if}";
    assert_full_coverage(svelte, "svelte");
}

#[test]
fn merged_spans_cover_real_tsx_output() {
    let tsx = "export function Counter({ initial }: Props): JSX.Element {\n  const [n, setN] = useState<number>(initial);\n  return <div className=\"c\" onClick={() => setN(n + 1)}>{n}</div>;\n}";
    assert_full_coverage(tsx, "tsx");
}
