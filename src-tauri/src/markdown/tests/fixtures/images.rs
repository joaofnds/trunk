pub(crate) fn image(rev: &str, path: &str) -> String {
    format!("<img src=\"trunk-asset://asset/?repo=%2Fr&amp;rev={rev}&amp;path={path}\">")
}
