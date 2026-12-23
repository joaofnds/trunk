use std::fmt::Write as FmtWrite;
use ts_rs::TS;

use serde::Serialize;

/// How rendered source positions differ from Git's line numbers on one side.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum SourceLineRewrite {
    FrontMatter {
        source_lines: usize,
        rendered_lines: usize,
    },
    Unsupported,
}

/// Split leading `---`-fenced YAML front matter off `md`, returning
/// `(yaml_body, rest_of_document)`. Mirrors comrak's delimiter detection: the doc
/// must open with a `---` line, and the body ends at the next line that is exactly
/// `---` or `...`. `None` when there is no front matter.
fn split_front_matter(md: &str) -> Option<(&str, &str)> {
    let rest = md
        .strip_prefix("---\n")
        .or_else(|| md.strip_prefix("---\r\n"))?;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let content = line.trim_end_matches(['\r', '\n']);
        if content == "---" || content == "..." {
            return Some((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    None
}

pub(super) fn prepare_diff_source(md: &str) -> (String, Option<SourceLineRewrite>) {
    // comrak counts lone \r line endings. Normalize before both the line diff
    // and extraction so they agree, and flag files whose Git numbering differs.
    let normalized = normalize_line_endings(md);
    let line_endings_shifted = md.lines().count() != normalized.lines().count();
    let unsupported = line_endings_shifted.then_some(SourceLineRewrite::Unsupported);
    let Some((yaml, rest)) = split_front_matter(&normalized) else {
        return (normalized, unsupported);
    };
    // A valid YAML mapping participates in the block diff as a key/value table.
    // For other YAML, comrak suppresses the front matter without moving the body.
    let Some(table) = front_matter_table_markdown(yaml) else {
        return (normalized, unsupported);
    };
    let rewrite = unsupported.or_else(|| {
        Some(SourceLineRewrite::FrontMatter {
            source_lines: normalized[..normalized.len() - rest.len()].lines().count(),
            rendered_lines: table.lines().count() + 1,
        })
    });
    (format!("{table}\n{rest}"), rewrite)
}

fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Build a `| Field | Value |` markdown table from a front-matter YAML mapping,
/// preserving key order. `None` if the YAML doesn't parse or its root isn't a map.
fn front_matter_table_markdown(yaml: &str) -> Option<String> {
    let docs = yaml_rust::YamlLoader::load_from_str(yaml).ok()?;
    let hash = docs.first()?.as_hash()?;
    let mut table = String::from("| Field | Value |\n| --- | --- |\n");
    for (key, value) in hash {
        let _ = writeln!(
            table,
            "| {} | {} |",
            md_cell(&yaml_inline(key)),
            md_cell(&yaml_inline(value))
        );
    }
    Some(table)
}

/// Render a YAML value as a compact one-line string for a table cell: scalars as
/// themselves, collections inline (`[a, b]`, `{k: v}`).
fn yaml_inline(y: &yaml_rust::Yaml) -> String {
    use yaml_rust::Yaml;
    match y {
        // `Real` keeps its source text rather than round-tripping through a
        // float, which is the same handling `String` gets.
        Yaml::String(s) | Yaml::Real(s) => s.clone(),
        Yaml::Integer(i) => i.to_string(),
        Yaml::Boolean(b) => b.to_string(),
        Yaml::Null => "null".to_string(),
        Yaml::Array(items) => {
            let inner: Vec<String> = items.iter().map(yaml_inline).collect();
            format!("[{}]", inner.join(", "))
        }
        Yaml::Hash(map) => {
            let inner: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", yaml_inline(k), yaml_inline(v)))
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
        Yaml::Alias(_) | Yaml::BadValue => String::new(),
    }
}

/// Escape a string to sit in one GFM table cell: newlines to spaces, `|` escaped.
fn md_cell(s: &str) -> String {
    s.replace(['\r', '\n'], " ").replace('|', "\\|")
}
