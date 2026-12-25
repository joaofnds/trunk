//! The frame as a web page, one span to a cell.

use ratatui::buffer::{Buffer, Cell};
use ratatui::style::{Color, Modifier};

use crate::sprite;

const TEXT: &str = "#d0d1d3";
const BACKGROUND: &str = "#030304";

pub(crate) fn page(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::from(
        "<!doctype html><meta charset=utf-8><style>body{margin:0;background:#030304}\
         pre{margin:0;padding:12px;font:13px/1.35 'JetBrains Mono',Menlo,monospace}\
         .s{display:inline-block;width:1ch;height:1.35em;vertical-align:top}\
         .s svg{display:block;width:100%;height:100%}</style><pre>",
    );
    for y in 0..area.height {
        for x in 0..area.width {
            out.push_str(&span(&buffer[(x, y)]));
        }
        out.push('\n');
    }
    out.push_str("</pre>");

    out
}

fn span(cell: &Cell) -> String {
    let (color, background) = (css(cell.fg, TEXT), css(cell.bg, BACKGROUND));
    let mut style = format!("color:{color};background:{background}");
    if cell.modifier.contains(Modifier::BOLD) {
        style.push_str(";font-weight:bold");
    }
    if cell.modifier.contains(Modifier::ITALIC) {
        style.push_str(";font-style:italic");
    }

    let symbol = cell.symbol();
    if let Some(svg) = symbol
        .chars()
        .next()
        .and_then(|glyph| sprite::svg(glyph, &color, &background))
    {
        return format!("<span class=s style=\"{style}\">{svg}</span>");
    }

    let symbol = symbol
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    format!("<span style=\"{style}\">{symbol}</span>")
}

fn css(color: Color, default: &str) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => default.to_owned(),
    }
}
