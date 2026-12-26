pub(super) fn printed_search_paths(search_path: &[&str], custom: &[&str]) -> Vec<u8> {
    let nodes = |nodes: &[&str]| -> String {
        let strings: Vec<String> = nodes
            .iter()
            .map(|node| format!("<string>{node}</string>"))
            .collect();
        strings.concat()
    };
    format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>dsAttrTypeStandard:CSPSearchPath</key><array>{}</array><key>dsAttrTypeStandard:SearchPath</key><array>{}</array></dict></plist>",
            nodes(custom),
            nodes(search_path)
        )
        .into_bytes()
}
