use super::*;

fn class_of(r: u8, g: u8, b: u8) -> &'static str {
    color_to_css_class(Color { r, g, b, a: 255 })
}

#[test]
fn color_mapping_keywords() {
    assert_eq!(class_of(180, 142, 173), "syn-keyword");
}

#[test]
fn color_mapping_strings() {
    assert_eq!(class_of(163, 190, 140), "syn-string");
}

#[test]
fn color_mapping_comments() {
    assert_eq!(class_of(101, 115, 126), "syn-comment");
}

#[test]
fn color_mapping_default_text_empty() {
    assert_eq!(class_of(192, 197, 206), "");
}

#[test]
fn color_mapping_unknown_fallback() {
    assert_eq!(class_of(1, 2, 3), "");
}

#[test]
fn color_mapping_interpolation_brace() {
    assert_eq!(class_of(171, 121, 103), "syn-punctuation");
}

#[test]
fn color_mapping_directive_attribute() {
    assert_eq!(class_of(150, 181, 180), "syn-attribute");
}
