//! Markup the window injects: HTML Trunk rendered, sanitized to what Trunk renders.
//!
//! The window injects it as it is, so whatever renders markup, here or on another
//! machine, sanitizes it with the one policy in this module. A reply from a server on
//! another machine is sanitized again on its arrival here, since that machine is not
//! trusted with the window
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).

use std::fmt;
use std::ops::Deref;
use ts_rs::TS;

use serde::Serialize;
use serde_json::Value;

const MARKUP: &str = "markup";

/// The `syn-*` classes `syntax::color_to_css_class` emits, the only classes a
/// `<span>` keeps, so fenced code keeps its highlighting and no other class does.
const SYN_CLASSES: &[&str] = &[
    "syn-keyword",
    "syn-string",
    "syn-comment",
    "syn-number",
    "syn-function",
    "syn-type",
    "syn-variable",
    "syn-punctuation",
    "syn-attribute",
    "syn-property",
];

pub(crate) const MD_TINT_CLASSES: &[&str] = &["md-added", "md-removed"];

/// The classes of the `<del>` and `<ins>` that mark changed words. The sanitizer strips any
/// other class from the two, and the window tints by class, so text the author struck
/// through is never tinted.
pub(crate) const MD_WORD_CLASSES: &[&str] = &["md-word-delete", "md-word-add"];

pub(crate) const FOLD_NOTE_CLASS: &str = "rendered-fold-note";

/// Rendered HTML, as the window is handed it: sanitized to what Trunk renders, and
/// named as markup on the wire so a reply from another machine is sanitized again
/// wherever in it markup sits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Markup {
    markup: String,
}

impl Markup {
    #[must_use]
    pub(crate) fn sanitized(html: &str) -> Self {
        Self {
            markup: sanitize(html),
        }
    }
}

impl Deref for Markup {
    type Target = str;

    fn deref(&self) -> &str {
        &self.markup
    }
}

impl fmt::Display for Markup {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.markup)
    }
}

#[must_use]
fn sanitize(html: &str) -> String {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(["span", "input"])
        .add_tag_attributes("input", ["checked", "disabled"])
        .set_tag_attribute_value("input", "type", "checkbox")
        .add_url_schemes(["trunk-asset"])
        .add_allowed_classes("span", SYN_CLASSES.iter().copied())
        .add_allowed_classes("tr", MD_TINT_CLASSES.iter().copied())
        .add_allowed_classes("li", MD_TINT_CLASSES.iter().copied())
        .add_allowed_classes("del", MD_WORD_CLASSES.iter().copied())
        .add_allowed_classes("ins", MD_WORD_CLASSES.iter().copied())
        .add_allowed_classes("li", [FOLD_NOTE_CLASS])
        .add_allowed_classes("tr", [FOLD_NOTE_CLASS]);
    builder.clean(html).to_string()
}

/// `value` with every markup in it, at any depth, sanitized as Trunk's own is, or
/// `None` when a markup in it holds anything but text, which no Trunk sends.
#[must_use]
pub(crate) fn sanitized_within(value: Value) -> Option<Value> {
    match value {
        Value::Array(values) => values
            .into_iter()
            .map(sanitized_within)
            .collect::<Option<_>>()
            .map(Value::Array),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, field)| {
                let field = if name == MARKUP {
                    Value::String(sanitize(field.as_str()?))
                } else {
                    sanitized_within(field)?
                };

                Some((name, field))
            })
            .collect::<Option<_>>()
            .map(Value::Object),
        scalar => Some(scalar),
    }
}

#[cfg(test)]
mod tests;
