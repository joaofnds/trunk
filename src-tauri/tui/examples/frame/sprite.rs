//! The graph's line and dot glyphs as svg.

use std::fmt::Write as _;

/// One cell, 60 by 135: the ratio of a 13px monospace cell at a line height of 1.35.
const WIDTH: f32 = 60.0;
const HEIGHT: f32 = 135.0;
const CENTRE: (f32, f32) = (WIDTH / 2.0, HEIGHT / 2.0);
const STROKE: f32 = 7.0;

/// A line or branch glyph drawn as kitty draws it, a sprite filling the whole cell, so the
/// lines of adjacent rows meet as they do in the terminal rather than leaving the gap a
/// browser font leaves. `None` for any other character.
pub(crate) fn svg(glyph: char, color: &str, background: &str) -> Option<String> {
    let body = match Sprite::of(glyph)? {
        Sprite::Lines(lines) => format!(
            "<g fill=\"none\" stroke=\"{color}\" stroke-width=\"{STROKE}\">{}</g>",
            paths(lines)
        ),
        Sprite::Dashed(line) => format!(
            "<g fill=\"none\" stroke=\"{color}\" stroke-width=\"{STROKE}\" stroke-dasharray=\"10 8\">{}</g>",
            path(line)
        ),
        Sprite::Dot { hollow, edges } => dot(edges, color, if hollow { background } else { color }),
    };

    Some(format!(
        "<svg viewBox=\"0 0 {WIDTH} {HEIGHT}\" preserveAspectRatio=\"none\">{body}</svg>"
    ))
}

/// What a glyph draws. A line is named by the edges it joins, or by the one edge it
/// reaches from the centre.
enum Sprite {
    Lines(&'static [&'static str]),
    Dashed(&'static str),
    Dot { hollow: bool, edges: &'static str },
}

impl Sprite {
    const fn of(glyph: char) -> Option<Self> {
        Some(match glyph {
            '─' | '\u{F5D0}' => Self::Lines(&["LR"]),
            '│' | '\u{F5D1}' => Self::Lines(&["UD"]),
            '┄' => Self::Dashed("LR"),
            '┊' => Self::Dashed("UD"),
            '╭' | '\u{F5D6}' => Self::Lines(&["DR"]),
            '╮' | '\u{F5D7}' => Self::Lines(&["DL"]),
            '╰' | '\u{F5D8}' => Self::Lines(&["UR"]),
            '╯' | '\u{F5D9}' => Self::Lines(&["UL"]),
            '┼' => Self::Lines(&["UD", "LR"]),
            '├' => Self::Lines(&["UD", "R"]),
            '┤' => Self::Lines(&["UD", "L"]),
            '┬' => Self::Lines(&["LR", "D"]),
            '┴' => Self::Lines(&["LR", "U"]),
            '\u{F5DA}'..='\u{F5ED}' => Self::Lines(COMBINED[offset(glyph, '\u{F5DA}')]),
            '\u{F5EE}'..='\u{F60D}' => {
                let index = offset(glyph, '\u{F5EE}');
                Self::Dot {
                    hollow: index % 2 == 1,
                    edges: DOTS[index / 2],
                }
            }
            _ => return None,
        })
    }
}

const fn offset(glyph: char, first: char) -> usize {
    (glyph as u32 - first as u32) as usize
}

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
    "", "R", "L", "LR", "D", "U", "UD", "RD", "LD", "RU", "LU", "UDR", "UDL", "LRD", "LRU", "UDLR",
];

fn paths(lines: &[&str]) -> String {
    lines.iter().copied().map(path).collect()
}

fn path(line: &str) -> String {
    let (cx, cy) = CENTRE;
    let sides: Vec<char> = line.chars().collect();

    match sides.as_slice() {
        &[side] => {
            let (x, y) = edge(side);
            format!("<path d=\"M{cx} {cy}L{x} {y}\"/>")
        }
        &['U', 'D'] | &['L', 'R'] => {
            let ((ax, ay), (bx, by)) = (edge(sides[0]), edge(sides[1]));
            format!("<path d=\"M{ax} {ay}L{bx} {by}\"/>")
        }
        &[a, b] => corner(a, b),
        _ => unreachable!("a line joins two edges at most"),
    }
}

const fn edge(side: char) -> (f32, f32) {
    let (cx, cy) = CENTRE;

    match side {
        'U' => (cx, 0.0),
        'D' => (cx, HEIGHT),
        'L' => (0.0, cy),
        _ => (WIDTH, cy),
    }
}

/// A corner rounded to a radius of half the cell's width, as kitty rounds one.
fn corner(from: char, to: char) -> String {
    let (cx, cy) = CENTRE;
    let turn = |side: char| {
        let (x, y) = edge(side);
        let length = (x - cx).hypot(y - cy);
        (cx + (x - cx) * cx / length, cy + (y - cy) * cx / length)
    };
    let ((ax, ay), (bx, by)) = (edge(from), edge(to));
    let ((ar, ar_y), (br, br_y)) = (turn(from), turn(to));

    format!("<path d=\"M{ax} {ay}L{ar} {ar_y}Q{cx} {cy} {br} {br_y}L{bx} {by}\"/>")
}

/// A dot of radius nine tenths of half the cell's width, as kitty draws one. The stroke
/// sits inside that radius, so a hollow dot is a ring of the line's width.
fn dot(edges: &str, color: &str, fill: &str) -> String {
    let (cx, cy) = CENTRE;
    let radius = 0.9f32.mul_add(cx, -STROKE / 2.0);
    let mut svg = format!("<g fill=\"none\" stroke=\"{color}\" stroke-width=\"{STROKE}\">");
    for side in edges.chars() {
        svg.push_str(&path(&side.to_string()));
    }
    let _ = write!(
        svg,
        "</g><g stroke=\"{color}\" stroke-width=\"{STROKE}\"><circle cx=\"{cx}\" cy=\"{cy}\" r=\"{radius}\" fill=\"{fill}\"/></g>"
    );

    svg
}
