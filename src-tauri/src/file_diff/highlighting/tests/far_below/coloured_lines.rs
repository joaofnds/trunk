use super::METHOD;
use crate::file_diff::highlighting::tests::shown::{added, highlighted, new_side, syntax_classes};

pub(super) fn classes_alone(path: &str, text: &str, line: &str) -> Vec<String> {
    let number = text
        .lines()
        .collect::<Vec<_>>()
        .iter()
        .rposition(|l| *l == line);
    let number = u32::try_from(number.expect("the line is in the text") + 1).unwrap();
    let lines = highlighted(path, [vec![added(number, line)]], new_side(text));

    syntax_classes(&lines[0])
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub(super) fn assert_statement_coloured(above: &str) {
    let text = format!("{above}{}}}\n", METHOD.repeat(60));

    let classes = classes_alone(
        "members.ts",
        &text,
        "\t\treturn grants.mayRemove(remover.role);",
    );

    assert_eq!(
        classes,
        [
            "syn-keyword",
            "syn-variable",
            "syn-function",
            "syn-variable",
            "syn-property"
        ]
    );
}
