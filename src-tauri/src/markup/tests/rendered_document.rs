use serde_json::Value;
use trunk_git::rev_spec::RevSpec;

use crate::markdown::{MarkdownDiffRequest, diff_markdown_blocks};

pub(super) fn trunk_rendered() -> Value {
    let document = |word: &str, step: &str, cell: &str, call: &str| {
        let list = (0..20)
            .map(|index| {
                if index == 9 {
                    format!("- item {step}")
                } else {
                    format!("- item {index}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        format!(
            "Some {word} here.\n\n- [x] done\n- [ ] {step}\n\n```js\nfunction main() {{ {call}(/a\\n/); }}\n```\n\n![logo](logo.png)\n\n| a | b |\n|---|---|\n| 1 | {cell} |\n\n{list}\n"
        )
    };
    let diff = diff_markdown_blocks(
        &document("text", "nine", "2", "run"),
        &document("words", "NINE", "3", "walk"),
        &MarkdownDiffRequest {
            repo_path: "/r".into(),
            asset_repo: "/r".into(),
            file_path: "d.md".into(),
            old_path: None,
            before_rev: RevSpec::Head,
            after_rev: RevSpec::WorkingTree,
            ignore_whitespace: false,
            context_lines: 1,
        },
    );

    serde_json::to_value(diff).unwrap()
}
