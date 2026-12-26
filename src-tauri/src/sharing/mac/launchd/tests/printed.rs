pub(super) fn printed_with(listed: &str) -> String {
    format!("disabled services = {{\n\t{listed}\n}}\n")
}
