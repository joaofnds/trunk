use super::CODE;
use crate::file_diff::highlighting::tests::shown::{added, highlighted, new_side, syntax_classes};

pub(super) fn classes_far_below(
    path: &str,
    opening: &str,
    filler: &str,
    line: &str,
) -> Vec<String> {
    let mut file: Vec<&str> = opening.lines().collect();
    file.resize(399, filler);
    file.push(line);
    let lines = highlighted(path, [vec![added(400, line)]], new_side(&file.join("\n")));

    syntax_classes(&lines[0])
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub(super) fn assert_keyword_coloured(path: &str, opening: &str) {
    let classes = classes_far_below(path, opening, CODE, CODE);

    assert!(
        classes.contains(&"syn-keyword".to_owned()),
        "got {classes:?}"
    );
}
