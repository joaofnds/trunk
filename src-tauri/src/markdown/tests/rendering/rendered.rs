use crate::markdown::rendering::{build_options, render_html};

pub(super) fn render(markdown: &str) -> String {
    render_html(markdown, &build_options()).to_string()
}
