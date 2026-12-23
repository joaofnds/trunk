use super::{
    Cell, DOWN, DOWN_LEFT, DOWN_RIGHT, Glyphs, LEFT, LEFT_RIGHT, RIGHT, Shape, UP, UP_DOWN,
    UP_LEFT, UP_RIGHT,
};
use crate::rails::Marker;

const fn glyph(shape: Shape) -> char {
    Cell { shape, color: 0 }.glyph(Glyphs::Branch)
}

/// Kitty's `decorations.c` builds U+F5DA to U+F5ED from a line and rounded corners, in
/// this order. Its corners are named for where they sit in a box: `TOP_LEFT` is ╭.
mod combined_lines_draw_as_kittys {
    use super::*;

    macro_rules! combined_glyph_cases {
        ($($name:ident: $pairs:expr => $glyph:expr,)*) => {$(
            #[test]
            fn $name() {
                let lines = Shape::Lines {
                    pairs: $pairs,
                    ends: 0,
                    solid: true,
                };

                assert_eq!(glyph(lines), $glyph);
            }
        )*};
    }

    combined_glyph_cases! {
        vline_and_bottom_left: UP_DOWN | UP_RIGHT => '\u{F5DA}',
        vline_and_top_left: UP_DOWN | DOWN_RIGHT => '\u{F5DB}',
        bottom_left_and_top_left: UP_RIGHT | DOWN_RIGHT => '\u{F5DC}',
        vline_and_bottom_right: UP_DOWN | UP_LEFT => '\u{F5DD}',
        vline_and_top_right: UP_DOWN | DOWN_LEFT => '\u{F5DE}',
        top_right_and_bottom_right: DOWN_LEFT | UP_LEFT => '\u{F5DF}',
        hline_and_top_right: LEFT_RIGHT | DOWN_LEFT => '\u{F5E0}',
        hline_and_top_left: LEFT_RIGHT | DOWN_RIGHT => '\u{F5E1}',
        top_left_and_top_right: DOWN_RIGHT | DOWN_LEFT => '\u{F5E2}',
        hline_and_bottom_right: LEFT_RIGHT | UP_LEFT => '\u{F5E3}',
        hline_and_bottom_left: LEFT_RIGHT | UP_RIGHT => '\u{F5E4}',
        bottom_left_and_bottom_right: UP_RIGHT | UP_LEFT => '\u{F5E5}',
        vline_and_bottom_left_and_bottom_right: UP_DOWN | UP_RIGHT | UP_LEFT => '\u{F5E6}',
        vline_and_top_left_and_top_right: UP_DOWN | DOWN_RIGHT | DOWN_LEFT => '\u{F5E7}',
        hline_and_top_right_and_bottom_right: LEFT_RIGHT | DOWN_LEFT | UP_LEFT => '\u{F5E8}',
        hline_and_bottom_left_and_top_left: LEFT_RIGHT | UP_RIGHT | DOWN_RIGHT => '\u{F5E9}',
        vline_and_top_left_and_bottom_right: UP_DOWN | DOWN_RIGHT | UP_LEFT => '\u{F5EA}',
        vline_and_top_right_and_bottom_left: UP_DOWN | DOWN_LEFT | UP_RIGHT => '\u{F5EB}',
        hline_and_top_left_and_bottom_right: LEFT_RIGHT | DOWN_RIGHT | UP_LEFT => '\u{F5EC}',
        hline_and_top_right_and_bottom_left: LEFT_RIGHT | DOWN_LEFT | UP_RIGHT => '\u{F5ED}',
    }
}

/// Kitty and Ghostty order the dots by the edges their lines reach, filled then hollow.
mod a_dot_draws_as_kittys_with_lines {
    use super::*;

    macro_rules! dot_cases {
        ($($name:ident: $edges:expr => $filled:expr, $hollow:expr,)*) => {$(
            #[test]
            fn $name() {
                let dot = |marker| glyph(Shape::Node { marker, edges: $edges });

                assert_eq!((dot(Marker::Commit), dot(Marker::Merge)), ($filled, $hollow));
            }
        )*};
    }

    dot_cases! {
        nowhere: 0 => '\u{F5EE}', '\u{F5EF}',
        right: RIGHT => '\u{F5F0}', '\u{F5F1}',
        left: LEFT => '\u{F5F2}', '\u{F5F3}',
        left_and_right: LEFT | RIGHT => '\u{F5F4}', '\u{F5F5}',
        down: DOWN => '\u{F5F6}', '\u{F5F7}',
        up: UP => '\u{F5F8}', '\u{F5F9}',
        up_and_down: UP | DOWN => '\u{F5FA}', '\u{F5FB}',
        right_and_down: RIGHT | DOWN => '\u{F5FC}', '\u{F5FD}',
        left_and_down: LEFT | DOWN => '\u{F5FE}', '\u{F5FF}',
        right_and_up: RIGHT | UP => '\u{F600}', '\u{F601}',
        left_and_up: LEFT | UP => '\u{F602}', '\u{F603}',
        up_and_down_and_right: UP | DOWN | RIGHT => '\u{F604}', '\u{F605}',
        up_and_down_and_left: UP | DOWN | LEFT => '\u{F606}', '\u{F607}',
        left_and_right_and_down: LEFT | RIGHT | DOWN => '\u{F608}', '\u{F609}',
        left_and_right_and_up: LEFT | RIGHT | UP => '\u{F60A}', '\u{F60B}',
        every_way: UP | DOWN | LEFT | RIGHT => '\u{F60C}', '\u{F60D}',
    }
}
