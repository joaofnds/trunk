use super::IndexedDiff;
use crate::line_origin::{OriginOptions, hunks};

/// The walk's lookups, as one scan over every hunk, which is too slow for a
/// large file but plainly right.
mod scanned {
    use crate::line_origin::Hunk;

    pub(super) fn adding(diff: &[Hunk], line: u32) -> Option<usize> {
        diff.iter().position(|hunk| {
            hunk.new_lines > 0 && hunk.new_start <= line && line < hunk.new_start + hunk.new_lines
        })
    }

    pub(super) fn touching(diff: &[Hunk], position: u32) -> Option<usize> {
        diff.iter().position(|hunk| {
            if hunk.new_lines == 0 {
                position == hunk.new_start
            } else {
                hunk.new_start - 1 <= position && position < hunk.new_start + hunk.new_lines
            }
        })
    }

    pub(crate) fn old_of(diff: &[Hunk], new: u32) -> u32 {
        let before = diff.iter().filter(|hunk| {
            if hunk.new_lines == 0 {
                hunk.new_start < new
            } else {
                hunk.new_start + hunk.new_lines <= new
            }
        });
        let (removed, added) = before.fold((0, 0), |(removed, added), hunk| {
            (removed + hunk.old_lines, added + hunk.new_lines)
        });
        new - added + removed
    }
}

#[test]
fn finds_each_hunk_as_a_scan_over_every_hunk_does() {
    // Every text of up to five lines drawn from two, against every other.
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
            let found = hunks(old.as_bytes(), new.as_bytes(), exact).unwrap();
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
