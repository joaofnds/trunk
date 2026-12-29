use trunk_git::widen;

use super::LET_LINE;
use crate::file_diff::highlighting::tests::shown::{added, highlighted, new_side, syntax_classes};

pub(super) fn rust_file(count: u32) -> String {
    vec![LET_LINE; widen::index(count)].join("\n")
}

pub(super) fn rust_file_with(count: u32, at: u32, line: &str) -> String {
    let mut lines = vec![LET_LINE; widen::index(count)];
    lines[widen::index(at) - 1] = line;

    lines.join("\n")
}

pub(super) fn classes_of<const N: usize>(shown: [u32; N], file: &str) -> [Vec<String>; N] {
    let hunks = shown.map(|lineno| vec![added(lineno, LET_LINE)]);
    let lines = highlighted("window.rs", hunks, new_side(file));
    let mut classes = lines.iter().map(|line| {
        syntax_classes(line)
            .into_iter()
            .map(str::to_owned)
            .collect()
    });

    std::array::from_fn(|_| classes.next().unwrap())
}

pub(super) fn colors_an_added_file_of(count: u32) -> bool {
    let whole = (1..=count).map(|lineno| added(lineno, LET_LINE)).collect();
    let lines = highlighted("window.rs", [whole], new_side(&rust_file(count)));

    is_code(&syntax_classes(lines.last().unwrap()))
}

pub(super) fn is_code<S: AsRef<str>>(classes: &[S]) -> bool {
    classes.iter().any(|class| class.as_ref() == "syn-keyword")
}
