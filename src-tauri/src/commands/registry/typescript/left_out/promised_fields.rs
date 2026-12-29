use syn::visit::Visit;

use crate::commands::registry::typescript::commands::mentions;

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

pub(super) fn promised(source: &str) -> Vec<String> {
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

struct Written {
    attribute: &'static str,
    word: &'static str,
}

impl Written {
    fn is_among(&self, attributes: &[syn::Attribute]) -> bool {
        attributes
            .iter()
            .filter(|attribute| attribute.path().is_ident(self.attribute))
            .filter_map(|attribute| attribute.meta.require_list().ok())
            .any(|list| mentions(list.tokens.clone(), self.word) > 0)
    }
}
