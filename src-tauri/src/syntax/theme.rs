use std::sync::LazyLock;

use syntect::highlighting::{Color, StyleModifier, Theme, ThemeItem, ThemeSettings};

const PLAIN: &str = "";

/// Each class the window colors, with the scopes of the grammars that take it. Where a
/// token matches several selectors the most specific one wins.
const CLASSES: [(&str, &str); 13] = [
    (
        PLAIN,
        "keyword.operator, variable.parameter.function, meta.class, meta.separator,
        punctuation.definition.string, punctuation.definition.variable,
        punctuation.definition.parameters, punctuation.definition.array,
        markup.ignored, markup.untracked, invalid.illegal",
    ),
    (
        "syn-keyword",
        "keyword, storage, meta.selector,
        keyword.operator.new, keyword.operator.expression, keyword.operator.word,
        keyword.operator.logical.python,
        markup.italic, punctuation.definition.italic, markup.changed",
    ),
    (
        "syn-string",
        "string, constant.other.symbol, constant.other.color,
        markup.raw.inline, markup.inserted",
    ),
    ("syn-comment", "comment, punctuation.definition.comment"),
    (
        "syn-number",
        "constant, keyword.other.unit, entity.other.attribute-name,
        meta.link, meta.image, markup.quote",
    ),
    (
        "syn-function",
        "entity.name.function, variable.function, support.function,
        keyword.other.special-method, meta.require,
        entity.other.attribute-name.id, punctuation.definition.entity,
        entity.name.section, markup.heading punctuation.definition.heading",
    ),
    (
        "syn-type",
        "entity.name.type, entity.name.class, entity.name.struct, entity.name.enum,
        entity.name.trait, entity.name.impl, entity.other.inherited-class,
        support.class, storage.type.go,
        support.type - support.type.property-name - support.type.custom-property
            - support.type.vendor-prefix - support.type.object,
        markup.bold, punctuation.definition.bold",
    ),
    (
        "syn-variable",
        "variable, entity.name.tag, string.other.link, markup.list, markup.deleted",
    ),
    (
        "syn-punctuation",
        "punctuation.section.embedded, variable.interpolation",
    ),
    (
        "syn-regexp",
        "string.regexp, source.regexp, constant.character.character-class.regexp,
        constant.other.character-class, constant.character.set.regexp",
    ),
    ("syn-escape", "constant.character.escape"),
    (
        "syn-attribute",
        "entity.other.attribute-name support.function",
    ),
    // TypeScript also scopes the colon and computed key expressions inside
    // the object key. Keep their punctuation and expression styling.
    (
        "syn-property",
        "meta.object-literal.key - punctuation - meta.object-literal.key meta.array.literal,
        meta.object-literal.key string.quoted - punctuation - meta.object-literal.key meta.array.literal,
        constant.other.object.key.js string.unquoted.label.js,
        meta.mapping.key.json string.quoted - punctuation,
        variable.other.property, variable.other.object.property, variable.object.property,
        support.variable.property",
    ),
];

/// syntect hands back only a style for each token, so a foreground here is no color: its
/// red is the place in `CLASSES` of the class the token takes.
pub(super) static THEME: LazyLock<Theme> = LazyLock::new(|| Theme {
    settings: ThemeSettings {
        foreground: Some(marker(0)),
        ..ThemeSettings::default()
    },
    scopes: (0..)
        .zip(CLASSES)
        .map(|(place, (_, selectors))| ThemeItem {
            scope: selectors.parse().expect("valid scope selectors"),
            style: StyleModifier {
                foreground: Some(marker(place)),
                ..StyleModifier::default()
            },
        })
        .collect(),
    ..Theme::default()
});

pub(super) fn class_marked_by(marker: Color) -> &'static str {
    CLASSES[usize::from(marker.r)].0
}

const fn marker(place: u8) -> Color {
    Color {
        r: place,
        g: 0,
        b: 0,
        a: 255,
    }
}
