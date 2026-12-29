use ratatui::style::Style;

use crate::app::App;
use crate::ui::tests::drawing::drawn;

pub(super) fn style_in_the_detail_pane(app: &mut App, text: &str) -> Style {
    let buffer = drawn(app, 132, 12);

    let (x, y) = (0..12)
        .find_map(|y| {
            let line: String = (92..132).map(|x| buffer[(x, y)].symbol()).collect();
            line.find(text)
                .map(|at| (92 + line[..at].chars().count(), y))
        })
        .unwrap_or_else(|| panic!("{text:?} is not in the detail pane"));

    buffer[(u16::try_from(x).unwrap(), y)].style()
}
