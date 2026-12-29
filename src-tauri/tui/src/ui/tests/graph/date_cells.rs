use crate::ui::tests::apps::{app_of, commit};
use crate::ui::tests::drawing::cells;

pub(super) fn date_cell(summary: &str, width: u16) -> Option<usize> {
    let mut commit = commit();
    commit.summary = summary.to_owned();
    let mut app = app_of(commit);

    let rows = cells(&mut app, width, 10);

    let row = rows.iter().find(|row| row.concat().contains("3mo ago"));

    row.and_then(|row| row.iter().position(|symbol| symbol == "3"))
}

macro_rules! alignment_cases {
    ($($name:ident: $summary:expr, $width:expr,)*) => {$(
        #[test]
        fn $name() {
            let plain = date_cell("fix: plain words", $width);

            assert!(plain.is_some(), "no date on the plain row");
            assert_eq!(date_cell($summary, $width), plain);
        }
    )*};
}

pub(super) use alignment_cases;
