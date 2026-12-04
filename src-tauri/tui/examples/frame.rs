//! Renders one frame of a repository's screen without a terminal, for a reviewer to
//! look at: `cargo run --example frame -- <repo> <width> <height> [html|text] [keys]`.
//!
//! `keys` are applied before the frame is drawn: `j` `k` `g` `G` move, `t` and `T`
//! switch pane right and left, `[` and `]` toggle the sidebar and the detail pane, `o`
//! opens.

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use trunk_tui::app::Action;
use trunk_tui::rails::Glyphs;
use trunk_tui::{loader, terminal, ui};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [repo, width, height, rest @ ..] = args.as_slice() else {
        eprintln!("usage: frame <repo> <width> <height> [html|text] [keys]");
        return ExitCode::FAILURE;
    };
    let (Ok(width), Ok(height)) = (width.parse::<u16>(), height.parse::<u16>()) else {
        eprintln!("frame: width and height are numbers of cells");
        return ExitCode::FAILURE;
    };
    let format = rest.first().map_or("text", String::as_str);
    let keys = rest.get(1).map_or("", String::as_str);

    let (mut app, repository) = match loader::open(Path::new(repo)) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("frame: {error}");
            return ExitCode::FAILURE;
        }
    };
    app.glyphs = terminal::from_env(|name| std::env::var(name).ok()).unwrap_or(Glyphs::Box);
    let page = usize::from(height.saturating_sub(3));
    for key in keys.chars() {
        let action = match key {
            'j' => Action::Down,
            'k' => Action::Up,
            'g' => Action::Top,
            'G' => Action::Bottom,
            't' => Action::NextPane,
            'T' => Action::PreviousPane,
            '[' => Action::ToggleSidebar,
            ']' => Action::ToggleDetail,
            'o' => Action::Open,
            _ => continue,
        };
        app.apply(action, page);
        loader::show_wanted_detail(&repository, &mut app);
    }
    loader::show_wanted_detail(&repository, &mut app);

    let now_minute = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() / 60);
    let now_minute = i64::try_from(now_minute).unwrap_or(i64::MAX);
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test backend");
    terminal
        .draw(|frame| ui::draw(frame, &mut app, now_minute))
        .expect("test backend");
    let buffer = terminal.backend().buffer();

    if format == "html" {
        print!("{}", html(buffer));
    } else {
        print!("{}", text(buffer));
    }

    ExitCode::SUCCESS
}

fn text(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::new();
    for y in 0..area.height {
        let line: String = (0..area.width).map(|x| buffer[(x, y)].symbol()).collect();
        out.push_str(line.trim_end());
        out.push('\n');
    }

    out
}

fn html(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::from(
        "<!doctype html><meta charset=utf-8><style>body{margin:0;background:#030304}\
         pre{margin:0;padding:12px;font:13px/1.35 'JetBrains Mono',Menlo,monospace}</style><pre>",
    );
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = &buffer[(x, y)];
            let mut style = format!(
                "color:{};background:{}",
                css(cell.fg, "#d0d1d3"),
                css(cell.bg, "#030304")
            );
            if cell.modifier.contains(Modifier::BOLD) {
                style.push_str(";font-weight:bold");
            }
            if cell.modifier.contains(Modifier::ITALIC) {
                style.push_str(";font-style:italic");
            }
            let symbol = cell
                .symbol()
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            let _ = write!(out, "<span style=\"{style}\">{symbol}</span>");
        }
        out.push('\n');
    }
    out.push_str("</pre>");

    out
}

fn css(color: Color, default: &str) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => default.to_owned(),
    }
}
