use super::LEO;

pub(super) fn record(raw: &str, paths: &[&[u8]]) -> Vec<u8> {
    let mut out = format!(
            "\x1e{LEO}\0\0Leo\0leo@example.invalid\x00200\0Ci\0ci@example.invalid\x00300\0Wait\0\n:{raw}\0"
        )
        .into_bytes();
    for path in paths {
        out.extend_from_slice(path);
        out.push(0);
    }

    out
}
