use trunk_git::diff::Origin;
use trunk_lib::file_diff::DiffLine;

pub(super) fn emphasized(lines: &[DiffLine]) -> Vec<(Origin, &str)> {
    let mut words = Vec::new();
    for line in lines {
        for span in line.spans.iter().filter(|span| span.emphasized) {
            let word = &line.content[span.start as usize..span.end as usize];
            words.push((line.origin, word));
        }
    }

    words
}
