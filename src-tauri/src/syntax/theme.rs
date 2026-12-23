use std::sync::LazyLock;
use syntect::highlighting::{Color, StyleModifier, Theme, ThemeItem, ThemeSet};

// The frontend chooses the actual property color. This distinct foreground
// carries the grammar's property classification through syntect's Style API.
const PROPERTY_RGB: (u8, u8, u8) = (156, 220, 254);

pub(super) static THEME: LazyLock<Theme> = LazyLock::new(|| {
    let mut theme = ThemeSet::load_defaults()
        .themes
        .remove("base16-ocean.dark")
        .expect("bundled base16-ocean.dark theme");
    // TypeScript also scopes the colon and computed key expressions inside
    // the object key. Keep their punctuation and expression styling.
    let selectors = "meta.object-literal.key - punctuation - meta.object-literal.key meta.array.literal,
        meta.object-literal.key string.quoted - punctuation - meta.object-literal.key meta.array.literal,
        constant.other.object.key.js string.unquoted.label.js,
        meta.mapping.key.json string.quoted - punctuation,
        variable.other.property, variable.other.object.property, variable.object.property,
        support.variable.property";
    let (r, g, b) = PROPERTY_RGB;
    theme.scopes.push(ThemeItem {
        scope: selectors.parse().expect("valid property scope selectors"),
        style: StyleModifier {
            foreground: Some(Color { r, g, b, a: 255 }),
            ..StyleModifier::default()
        },
    });
    theme
});

/// Map a syntect foreground Color (from base16-ocean.dark theme) to a CSS class name.
/// Colors discovered by running `highlight_line()` on sample code and observing
/// the actual RGB values the theme produces for each token type.
/// Returns empty string for default/plain text colors (no syntax class needed).
pub(super) const fn color_to_css_class(color: Color) -> &'static str {
    match (color.r, color.g, color.b) {
        PROPERTY_RGB => "syn-property",
        // Keywords: fn, let, if, return, class, def, pub, use, mod, etc.
        (180, 142, 173) => "syn-keyword",
        // Strings: "hello", 'world'
        (163, 190, 140) => "syn-string",
        // Comments: //, #, /* */
        (101, 115, 126) => "syn-comment",
        // Numbers and built-in constants: 42, true, false, null
        (208, 135, 112) => "syn-number",
        // Function names: main, foo
        (143, 161, 179) => "syn-function",
        // Type/class names: Bar, MyStruct (entity.name.class)
        (235, 203, 139) => "syn-type",
        // Variables/parameters (Python scope: variable.parameter)
        (191, 97, 106) => "syn-variable",
        // Interpolation / JSX-expression braces: {#if}, {label}, JSX {…} (two-face)
        (171, 121, 103) => "syn-punctuation",
        // Event-directive prefix: the `on` in Svelte's on:click (two-face)
        (150, 181, 180) => "syn-attribute",
        // Default foreground text (punctuation, operators, identifiers) falls in
        // with the catch-all: neither gets a class.
        _ => "",
    }
}

#[cfg(test)]
mod tests;
