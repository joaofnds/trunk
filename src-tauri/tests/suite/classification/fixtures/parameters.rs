use crate::commands::Parameter;

pub(crate) fn named_strings(names: &[&str]) -> Vec<Parameter> {
    names
        .iter()
        .map(|name| Parameter {
            name: (*name).to_owned(),
            written: "String".to_owned(),
        })
        .collect()
}
