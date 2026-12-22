//! Renders one frame of a repository's screen without a terminal, for a reviewer to
//! look at: `cargo run --example frame -- <repo> <width> <height> [html|text] [keys]`.
//!
//! `keys` are applied before the frame is drawn: `j` `k` `g` `G` move, `h` and `l`
//! focus the pane beside, `t` and `T` cycle the panes right and left, `[` and `]`
//! toggle the sidebar and the detail pane, `J` and `K` step through the files, `}`
//! and `{` through the hunks, `o` opens, `b` goes back, `q` closes
//! and `?` lists the keys.

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use trunk_git::environment::Environment;
use trunk_tui::app::{Action, Motion};
use trunk_tui::clock;
use trunk_tui::rails::Glyphs;
use trunk_tui::{loader, terminal, ui};

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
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
    #[expect(clippy::disallowed_methods, reason = "this example starts here")]
    let environment = Environment::of_this_process();
    app.glyphs = terminal::from_env(|name| environment.text(name)).unwrap_or(Glyphs::Box);
    let page = usize::from(height.saturating_sub(3));
    for key in keys.chars() {
        let action = match key {
            'j' => Action::Move(Motion::Down),
            'k' => Action::Move(Motion::Up),
            'g' => Action::Move(Motion::Top),
            'G' => Action::Move(Motion::Bottom),
            't' => Action::NextPane,
            'h' => Action::FocusLeft,
            'l' => Action::FocusRight,
            'T' => Action::PreviousPane,
            '[' => Action::ToggleSidebar,
            ']' => Action::ToggleDetail,
            'o' => Action::Open,
            '?' => Action::Help,
            'J' => Action::NextFile,
            'K' => Action::PreviousFile,
            '}' => Action::NextHunk,
            '{' => Action::PreviousHunk,
            'b' => Action::Back,
            'q' => Action::Close,
            _ => continue,
        };
        app.apply(action, page);
        repository.show_wanted(&mut app);
    }
    repository.show_wanted(&mut app);

    let now_minute = clock::minute_of(clock::since_epoch());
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
         pre{margin:0;padding:12px;font:13px/1.35 'JetBrains Mono',Menlo,monospace}\
         .s{display:inline-block;width:1ch;height:1.35em;vertical-align:top}\
         .s svg{display:block;width:100%;height:100%}</style><pre>",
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
            let symbol = cell.symbol();
            if let Some(svg) = symbol
                .chars()
                .next()
                .and_then(|glyph| sprite(glyph, &css(cell.fg, "#d0d1d3"), &css(cell.bg, "#030304")))
            {
                let _ = write!(out, "<span class=s style=\"{style}\">{svg}</span>");
                continue;
            }
            let symbol = symbol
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

/// A line or branch glyph drawn as kitty draws it, a sprite filling the whole cell, so the
/// lines of adjacent rows meet as they do in the terminal rather than leaving the gap a
/// browser font leaves. `None` for any other character.
fn sprite(glyph: char, colour: &str, background: &str) -> Option<String> {
    sprite_of(glyph).map(|sprite| draw(&sprite, colour, background))
}

/// What a sprite draws: lines between two edges or from the centre to one, a dot whose
/// lines reach the edges named, and whether the lines are dashed.
struct Sprite {
    lines: Vec<&'static str>,
    dot: Option<(bool, &'static str)>,
    dashed: bool,
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn sprite_of(glyph: char) -> Option<Sprite> {
    /// Lines a combined glyph draws, from U+F5DA, in kitty's order.
    const COMBINED: [&[&str]; 20] = [
        &["UD", "UR"],
        &["UD", "DR"],
        &["UR", "DR"],
        &["UD", "UL"],
        &["UD", "DL"],
        &["DL", "UL"],
        &["LR", "DL"],
        &["LR", "DR"],
        &["DR", "DL"],
        &["LR", "UL"],
        &["LR", "UR"],
        &["UR", "UL"],
        &["UD", "UR", "UL"],
        &["UD", "DR", "DL"],
        &["LR", "DL", "UL"],
        &["LR", "UR", "DR"],
        &["UD", "DR", "UL"],
        &["UD", "DL", "UR"],
        &["LR", "DR", "UL"],
        &["LR", "DL", "UR"],
    ];
    /// The edges a dot's lines reach, from U+F5EE, each filled then hollow.
    const DOTS: [&str; 16] = [
        "", "R", "L", "LR", "D", "U", "UD", "RD", "LD", "RU", "LU", "UDR", "UDL", "LRD", "LRU",
        "UDLR",
    ];

    let code = u32::from(glyph);
    let (lines, dot, dashed): (Vec<&'static str>, Option<(bool, &'static str)>, bool) = match glyph
    {
        '─' | '\u{F5D0}' => (vec!["LR"], None, false),
        '│' | '\u{F5D1}' => (vec!["UD"], None, false),
        '┄' => (vec!["LR"], None, true),
        '┊' => (vec!["UD"], None, true),
        '╭' | '\u{F5D6}' => (vec!["DR"], None, false),
        '╮' | '\u{F5D7}' => (vec!["DL"], None, false),
        '╰' | '\u{F5D8}' => (vec!["UR"], None, false),
        '╯' | '\u{F5D9}' => (vec!["UL"], None, false),
        '┼' => (vec!["UD", "LR"], None, false),
        '├' => (vec!["UD", "R"], None, false),
        '┤' => (vec!["UD", "L"], None, false),
        '┬' => (vec!["LR", "D"], None, false),
        '┴' => (vec!["LR", "U"], None, false),
        '\u{F5DA}'..='\u{F5ED}' => (COMBINED[(code - 0xF5DA) as usize].to_vec(), None, false),
        '\u{F5EE}'..='\u{F60D}' => {
            let index = code - 0xF5EE;
            (
                Vec::new(),
                Some((index % 2 == 1, DOTS[(index / 2) as usize])),
                false,
            )
        }
        _ => return None,
    };

    Some(Sprite { lines, dot, dashed })
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn draw(sprite: &Sprite, colour: &str, background: &str) -> String {
    // One cell, 60 by 135: the ratio of a 13px monospace cell at a line height of 1.35.
    let (width, height) = (60.0_f32, 135.0_f32);
    let (cx, cy) = (width / 2.0, height / 2.0);
    let edge = |side: char| match side {
        'U' => (cx, 0.0),
        'D' => (cx, height),
        'L' => (0.0, cy),
        _ => (width, cy),
    };
    let stroke = 7.0;
    let dash = if sprite.dashed {
        " stroke-dasharray=\"10 8\""
    } else {
        ""
    };
    let mut svg = format!(
        "<svg viewBox=\"0 0 {width} {height}\" preserveAspectRatio=\"none\"><g fill=\"none\" stroke=\"{colour}\" stroke-width=\"{stroke}\"{dash}>"
    );
    let mut stroke_line = |line: &str| {
        let sides: Vec<char> = line.chars().collect();
        match sides.as_slice() {
            [side] => {
                let (x, y) = edge(*side);
                let _ = write!(svg, "<path d=\"M{cx} {cy}L{x} {y}\"/>");
            }
            [a, b] if line == "UD" || line == "LR" => {
                let ((ax, ay), (bx, by)) = (edge(*a), edge(*b));
                let _ = write!(svg, "<path d=\"M{ax} {ay}L{bx} {by}\"/>");
            }
            [a, b] => {
                // A rounded corner of radius half the cell's width, as kitty rounds one.
                let radius = cx;
                let toward = |side: char| {
                    let (x, y) = edge(side);
                    let length = (x - cx).hypot(y - cy);
                    (
                        cx + (x - cx) * radius / length,
                        cy + (y - cy) * radius / length,
                    )
                };
                let ((ax, ay), (bx, by)) = (edge(*a), edge(*b));
                let ((ar, ar_y), (br, br_y)) = (toward(*a), toward(*b));
                let _ = write!(
                    svg,
                    "<path d=\"M{ax} {ay}L{ar} {ar_y}Q{cx} {cy} {br} {br_y}L{bx} {by}\"/>"
                );
            }
            _ => {}
        }
    };
    for line in &sprite.lines {
        stroke_line(line);
    }
    if let Some((hollow, edges)) = sprite.dot {
        for side in edges.chars() {
            stroke_line(&side.to_string());
        }
        // A dot of radius nine tenths of half the cell's width, as kitty draws one; the
        // stroke sits inside that radius so a hollow dot is a ring of the line's width.
        let radius = 0.9f32.mul_add(cx, -stroke / 2.0);
        let fill = if hollow { background } else { colour };
        let _ = write!(
            svg,
            "</g><g stroke=\"{colour}\" stroke-width=\"{stroke}\"><circle cx=\"{cx}\" cy=\"{cy}\" r=\"{radius}\" fill=\"{fill}\"/>"
        );
    }
    svg.push_str("</g></svg>");

    svg
}
