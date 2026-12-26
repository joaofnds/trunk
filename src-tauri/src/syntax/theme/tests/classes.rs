use syntect::highlighting::Color;

use crate::syntax::theme::color_to_css_class;

pub(super) fn class_of(r: u8, g: u8, b: u8) -> &'static str {
    color_to_css_class(Color { r, g, b, a: 255 })
}
