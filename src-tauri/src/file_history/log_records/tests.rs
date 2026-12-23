use super::*;

const LEO: &str = "1111111111111111111111111111111111111111";
const BLOB_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BLOB_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn record(raw: &str, paths: &[&[u8]]) -> Vec<u8> {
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

#[test]
fn a_change_carries_the_commit_and_its_author_and_committer_as_git_printed_them() {
    let output = record(
        &format!("100644 100644 {BLOB_A} {BLOB_B} M"),
        &[b"retry.ts"],
    );

    let changes = parse_log(&output).unwrap();

    assert_eq!(
        changes,
        [FileChange {
            commit: LEO.parse().unwrap(),
            parents: vec![],
            summary: "Wait".to_owned(),
            author_name: "Leo".to_owned(),
            author_email: "leo@example.invalid".to_owned(),
            author_timestamp: 200,
            committer_name: "Ci".to_owned(),
            committer_email: "ci@example.invalid".to_owned(),
            committer_timestamp: 300,
            path: "retry.ts".to_owned(),
            path_bytes: None,
            change: Change::Edited,
        }]
    );
}

#[test]
fn a_copy_names_the_file_it_began_as() {
    let output = record(
        &format!("100644 100644 {BLOB_A} {BLOB_A} C100"),
        &[b"retry.ts", b"backoff.ts"],
    );

    let changes = parse_log(&output).unwrap();

    assert_eq!(changes[0].path, "backoff.ts");
    assert_eq!(
        changes[0].change,
        Change::Copied(CameFrom {
            old_path: "retry.ts".to_owned(),
            old_path_bytes: None,
            edited: false,
        })
    );
}

#[test]
fn a_change_of_type_reads_as_one() {
    let output = record(&format!("100644 120000 {BLOB_A} {BLOB_B} T"), &[b"link"]);

    let changes = parse_log(&output).unwrap();

    assert_eq!(changes[0].change, Change::TypeChanged);
}

#[test]
fn a_path_that_is_not_utf8_keeps_its_bytes() {
    let output = record(
        &format!("100644 100644 {BLOB_A} {BLOB_B} M"),
        &[b"caf\xe9.ts"],
    );

    let changes = parse_log(&output).unwrap();

    assert_eq!(changes[0].path, "caf\\xe9.ts");
    assert_eq!(changes[0].path_bytes, Some(b"caf\xe9.ts".to_vec()));
}

#[test]
fn a_root_commit_has_no_parents_and_a_merge_has_each_of_its_own() {
    let mut output = record(
        &format!("000000 100644 {BLOB_A} {BLOB_B} A"),
        &[b"retry.ts"],
    );
    let merge = record(
        &format!("100644 100644 {BLOB_A} {BLOB_B} M"),
        &[b"retry.ts"],
    );
    let merge = String::from_utf8(merge).unwrap().replacen(
        &format!("{LEO}\0\0"),
        &format!("{LEO}\0{BLOB_A} {BLOB_B}\0"),
        1,
    );
    output.splice(0..0, merge.into_bytes());

    let changes = parse_log(&output).unwrap();

    let parents: Vec<&[CommitId]> = changes.iter().map(|c| c.parents.as_slice()).collect();
    assert_eq!(
        parents,
        [
            &[BLOB_A.parse().unwrap(), BLOB_B.parse().unwrap()][..],
            &[][..]
        ]
    );
}

#[test]
fn a_status_trunk_does_not_know_is_refused() {
    let output = record(
        &format!("100644 100644 {BLOB_A} {BLOB_B} X"),
        &[b"retry.ts"],
    );

    let error = parse_log(&output).unwrap_err();

    assert_eq!(error.code, Code::FileHistoryOutput);
}

#[test]
fn a_commit_without_its_change_is_refused() {
    let output = format!(
        "\x1e{LEO}\0\0Leo\0leo@example.invalid\x00200\0Ci\0ci@example.invalid\x00300\0Wait\0"
    );

    let error = parse_log(output.as_bytes()).unwrap_err();

    assert_eq!(error.code, Code::FileHistoryOutput);
}

#[test]
fn a_commit_named_by_no_id_is_refused() {
    let output = record(
        &format!("100644 100644 {BLOB_A} {BLOB_B} M"),
        &[b"retry.ts"],
    );
    let output = String::from_utf8(output).unwrap().replacen(LEO, "main", 1);

    let error = parse_log(output.as_bytes()).unwrap_err();

    assert_eq!(error.code, Code::FileHistoryOutput);
}
