//! ts-rs types a field serde can leave out as always there unless it carries
//! `#[ts(optional)]`, and the frontend then reads `undefined` out of a field its type
//! promises.

use std::path::Path;

use syn::visit::Visit;

use super::commands::{mentions, sources::rust_sources};

const CRATES: [&str; 3] = ["src", "git/src", "review/src"];

/// The fields of a source's reply types that serde can leave out and TypeScript is told
/// are always there.
fn promised(source: &str) -> Vec<String> {
    let mut fields = PromisedFields(Vec::new());
    fields.visit_file(&syn::parse_file(source).unwrap());
    fields.0
}

struct PromisedFields(Vec<String>);

impl PromisedFields {
    fn read<'ast>(
        &mut self,
        owner: &syn::Ident,
        attributes: &[syn::Attribute],
        fields: impl Iterator<Item = &'ast syn::Field>,
    ) {
        if !DERIVES_TS.is_among(attributes) {
            return;
        }

        self.0.extend(
            fields
                .filter(|field| LEFT_OUT_BY_SERDE.is_among(&field.attrs))
                .filter(|field| !OPTIONAL_TO_TS.is_among(&field.attrs))
                .filter_map(|field| field.ident.as_ref())
                .map(|name| format!("{owner}.{name}")),
        );
    }
}

impl<'ast> Visit<'ast> for PromisedFields {
    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.read(&item.ident, &item.attrs, item.fields.iter());
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        let fields = item.variants.iter().flat_map(|variant| &variant.fields);
        self.read(&item.ident, &item.attrs, fields);
    }
}

/// A word written inside an attribute, as `optional` is in `#[ts(optional)]`.
struct Written {
    attribute: &'static str,
    word: &'static str,
}

const DERIVES_TS: Written = Written {
    attribute: "derive",
    word: "TS",
};

const LEFT_OUT_BY_SERDE: Written = Written {
    attribute: "serde",
    word: "skip_serializing_if",
};

const OPTIONAL_TO_TS: Written = Written {
    attribute: "ts",
    word: "optional",
};

impl Written {
    fn is_among(&self, attributes: &[syn::Attribute]) -> bool {
        attributes
            .iter()
            .filter(|attribute| attribute.path().is_ident(self.attribute))
            .filter_map(|attribute| attribute.meta.require_list().ok())
            .any(|list| mentions(list.tokens.clone(), self.word) > 0)
    }
}

#[test]
fn a_field_serde_can_leave_out_is_optional_to_the_frontend() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    let found: Vec<String> = CRATES
        .into_iter()
        .flat_map(|source| rust_sources(&root.join(source)))
        .flat_map(|path| promised(&std::fs::read_to_string(path).unwrap()))
        .collect();

    assert_eq!(found, Vec::<String>::new(), "give each #[ts(optional)]");
}

#[test]
fn a_field_left_out_without_ts_optional_is_found() {
    let source = r#"
        #[derive(Serialize, TS)]
        struct Reply {
            #[serde(skip_serializing_if = "Option::is_none")]
            hidden: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            #[ts(optional)]
            told: Option<u32>,
        }
    "#;

    assert_eq!(promised(source), ["Reply.hidden"]);
}

#[test]
fn a_field_of_a_type_no_command_answers_with_is_let_be() {
    let source = r#"
        #[derive(Serialize)]
        struct Printed {
            #[serde(skip_serializing_if = "Option::is_none")]
            hidden: Option<u32>,
        }
    "#;

    assert_eq!(promised(source), Vec::<String>::new());
}
