use super::IndexedDiff;
use crate::line_origin::{OriginOptions, changed_runs};

mod scanned {
    use crate::changed_run::ChangedRun;

    pub(super) fn adding(diff: &[ChangedRun], line: u32) -> Option<usize> {
        diff.iter().position(|run| run.new_lines.contains(&line))
    }

    pub(super) fn touching(diff: &[ChangedRun], position: u32) -> Option<usize> {
        diff.iter()
            .position(|run| (run.new_lines.start - 1..run.new_lines.end).contains(&position))
    }

    pub(crate) fn old_of(diff: &[ChangedRun], new: u32) -> u32 {
        let before = diff.iter().filter(|run| run.new_lines.end <= new);
        let (removed, added) = before.fold((0, 0), |(removed, added), run| {
            (
                removed + run.old_lines.end - run.old_lines.start,
                added + run.new_lines.end - run.new_lines.start,
            )
        });
        new - added + removed
    }
}

#[test]
fn finds_each_run_as_a_scan_over_every_run_does() {
    let texts: Vec<String> = (0..=5u32)
        .flat_map(|length| {
            (0..1u32 << length).map(move |bits| {
                (0..length)
                    .map(|line| if bits >> line & 1 == 1 { "a\n" } else { "b\n" })
                    .collect()
            })
        })
        .collect();

    let exact = OriginOptions {
        ignore_whitespace: false,
    };

    for old in &texts {
        for new in &texts {
            let found = changed_runs(old.as_bytes(), new.as_bytes(), exact).unwrap();
            let diff = IndexedDiff::new(found.clone());
            let lines = u32::try_from(new.lines().count()).unwrap();
            for at in 0..=lines + 1 {
                let case = format!("{old:?} -> {new:?} at {at}");
                assert_eq!(diff.adding(at), scanned::adding(&found, at), "{case}");
                assert_eq!(diff.touching(at), scanned::touching(&found, at), "{case}");
                if scanned::adding(&found, at).is_none() {
                    assert_eq!(diff.old_of(at), scanned::old_of(&found, at), "{case}");
                }
            }
        }
    }
}
