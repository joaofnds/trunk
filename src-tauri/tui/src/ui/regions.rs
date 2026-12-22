//! Where each part of the screen goes.

use ratatui::layout::{Constraint, Layout, Margin, Rect};

use crate::app::App;

const WIDE_TERMINAL: u16 = 120;
const WIDE_SIDEBAR: u16 = 32;
const NARROW_SIDEBAR: u16 = 24;
/// The detail pane's cells beside its divider.
const WIDE_DETAIL: u16 = 39;
const NARROW_DETAIL: u16 = 29;

/// Where each part of the screen goes in `area`.
pub(super) struct Regions {
    pub(super) tabs: Rect,
    pub(super) sidebar: Rect,
    pub(super) divider: Rect,
    pub(super) graph: Rect,
    pub(super) graph_header: Rect,
    pub(super) graph_rows: Rect,
    pub(super) detail_divider: Rect,
    pub(super) detail_header: Rect,
    pub(super) detail_rows: Rect,
    pub(super) hints: Rect,
}

impl Regions {
    pub(super) fn of(area: Rect, app: &App) -> Self {
        let (sidebar_shown, detail_shown) = (app.sidebar_shown(), app.detail_shown());
        let [tabs, body, hints] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
        let sidebar_width = if !sidebar_shown {
            0
        } else if area.width >= WIDE_TERMINAL {
            WIDE_SIDEBAR
        } else {
            NARROW_SIDEBAR
        };
        let detail_width = if !detail_shown {
            0
        } else if area.width >= WIDE_TERMINAL {
            WIDE_DETAIL
        } else {
            NARROW_DETAIL
        };
        // The graph's last column stops a cell short of the detail pane's divider, as the
        // sidebar's text stops short of its own.
        let [sidebar, divider, graph, _, detail_divider, detail] = Layout::horizontal([
            Constraint::Length(sidebar_width),
            Constraint::Length(u16::from(sidebar_shown)),
            Constraint::Min(0),
            Constraint::Length(u16::from(detail_shown)),
            Constraint::Length(u16::from(detail_shown)),
            Constraint::Length(detail_width),
        ])
        .areas(body);
        let [graph_header, graph_rows] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(graph);
        // One cell of margin either side of the text, as the GUI pads its panel.
        let detail = detail.inner(Margin::new(1, 0));
        let [detail_header, detail_rows] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(detail);

        Self {
            tabs,
            sidebar,
            divider,
            graph,
            graph_header,
            graph_rows,
            detail_divider,
            detail_header,
            detail_rows,
            hints,
        }
    }
}
