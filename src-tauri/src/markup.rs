//! Markup the window injects: HTML Trunk rendered, cleaned to what Trunk renders.
//!
//! The window injects it as it is, so whatever renders markup, here or on another
//! machine, cleans it with the one policy in this module. A reply from a server on
//! another machine is cleaned again on its arrival here, since that machine is not
//! trusted with the window
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).

use std::fmt;
use std::ops::Deref;

use serde::Serialize;
use serde_json::Value;

use crate::commands::markdown::{FOLD_NOTE_CLASS, MD_TINT_CLASSES, MD_WORD_CLASSES, SYN_CLASSES};

/// The field that holds markup in a value the window is answered with.
const MARKUP: &str = "markup";

/// Rendered HTML, as the window is handed it: cleaned to what Trunk renders, and
/// named as markup on the wire so a reply from another machine is cleaned again
/// wherever in it markup sits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Markup {
    markup: String,
}

impl Markup {
    /// `html` cleaned to what Trunk renders.
    #[must_use]
    pub fn sanitized(html: &str) -> Self {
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

/// `html` with everything taken out that Trunk does not render: any tag, attribute,
/// class or URL scheme outside the policy.
#[must_use]
fn sanitize(html: &str) -> String {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(["span", "input"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("td", ["colspan"])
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

/// `value` with every markup in it, at any depth, cleaned as Trunk's own is. A
/// markup that holds no text is left empty, since only text is ever rendered.
#[must_use]
pub fn sanitized_within(value: Value) -> Value {
    match value {
        Value::Array(values) => Value::Array(values.into_iter().map(sanitized_within).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(name, field)| {
                    let field = if name == MARKUP {
                        Value::String(sanitize(field.as_str().unwrap_or_default()))
                    } else {
                        sanitized_within(field)
                    };

                    (name, field)
                })
                .collect(),
        ),
        scalar => scalar,
    }
}
