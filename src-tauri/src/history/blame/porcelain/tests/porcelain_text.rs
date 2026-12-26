pub(super) fn details(oid: &str, header: &str, name: &str, summary: &str) -> String {
    format!(
        "{oid} {header}\n\
             author {name}\n\
             author-mail <{name}@example.invalid>\n\
             author-time 1700000000\n\
             author-tz +0100\n\
             committer Ci\n\
             committer-mail <ci@example.invalid>\n\
             committer-time 1700000100\n\
             committer-tz +0000\n\
             summary {summary}\n"
    )
}
