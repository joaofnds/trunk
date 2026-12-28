use std::sync::LazyLock;
use syntect::highlighting::{Color, StyleModifier, Theme, ThemeItem, ThemeSet};

// The frontend chooses the actual property color. This distinct foreground
// carries the grammar's property classification through syntect's Style API.
const PROPERTY_RGB: (u8, u8, u8) = (156, 220, 254);
const FUNCTION_RGB: (u8, u8, u8) = (143, 161, 179);
const ATTRIBUTE_RGB: (u8, u8, u8) = (150, 181, 180);

pub(super) static THEME: LazyLock<Theme> = LazyLock::new(|| {
    let mut theme = ThemeSet::load_defaults()
        .themes
        .remove("base16-ocean.dark")
        .expect("bundled base16-ocean.dark theme");
    // TypeScript also scopes the colon and computed key expressions inside
    // the object key. Keep their punctuation and expression styling.
    let properties = "meta.object-literal.key - punctuation - meta.object-literal.key meta.array.literal,
        meta.object-literal.key string.quoted - punctuation - meta.object-literal.key meta.array.literal,
        constant.other.object.key.js string.unquoted.label.js,
        meta.mapping.key.json string.quoted - punctuation,
        variable.other.property, variable.other.object.property, variable.object.property,
        support.variable.property";
    let built_in_functions = colored("support.function", FUNCTION_RGB);
    let svelte_directives = colored(
        "entity.other.attribute-name support.function",
        ATTRIBUTE_RGB,
    );
    theme
        .scopes
        .retain(|rule| rule.scope != built_in_functions.scope);
    theme.scopes.extend([
        colored(properties, PROPERTY_RGB),
        built_in_functions,
        svelte_directives,
    ]);

    theme
});

fn colored(selectors: &str, (r, g, b): (u8, u8, u8)) -> ThemeItem {
    ThemeItem {
        scope: selectors.parse().expect("valid scope selectors"),
        style: StyleModifier {
            foreground: Some(Color { r, g, b, a: 255 }),
            ..StyleModifier::default()
        },
    }
}

/// The colors are the RGB values base16-ocean.dark gives each token type, read by running
/// `highlight_line()` on sample code.
pub(super) const fn color_to_css_class(color: Color) -> &'static str {
    match (color.r, color.g, color.b) {
        PROPERTY_RGB => "syn-property",
        (180, 142, 173) => "syn-keyword",
        (163, 190, 140) => "syn-string",
        (101, 115, 126) => "syn-comment",
        (208, 135, 112) => "syn-number",
        FUNCTION_RGB => "syn-function",
        (235, 203, 139) => "syn-type",
        (191, 97, 106) => "syn-variable",
        // Interpolation / JSX-expression braces: {#if}, {label}, JSX {…} (two-face)
        (171, 121, 103) => "syn-punctuation",
        // Event-directive prefix: the `on` in Svelte's on:click (two-face)
        ATTRIBUTE_RGB => "syn-attribute",
        _ => "",
    }
}

#[cfg(test)]
mod tests;
