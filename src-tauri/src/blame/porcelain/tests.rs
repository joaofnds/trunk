use std::collections::BTreeMap;

use super::*;

const LEO: &str = "1111111111111111111111111111111111111111";
const MIA: &str = "2222222222222222222222222222222222222222";

fn details(oid: &str, header: &str, name: &str, summary: &str) -> String {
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

fn commit(name: &str, summary: &str) -> BlameCommit {
    BlameCommit {
        summary: summary.to_owned(),
        author_name: name.to_owned(),
        author_email: format!("{name}@example.invalid"),
        author_timestamp: 1_700_000_000,
        committer_name: "Ci".to_owned(),
        committer_email: "ci@example.invalid".to_owned(),
        committer_timestamp: 1_700_000_100,
        boundary: false,
    }
}

fn run(line: u32, count: u32, oid: &str, source_line: u32) -> BlameRun {
    BlameRun {
        line,
        count,
        commit: oid.parse().unwrap(),
        source_path: "retry.ts".to_owned(),
        source_path_bytes: None,
        source_line,
        credit: Credit::Changed,
        before: None,
    }
}

#[test]
fn a_run_credits_its_commit_with_the_author_and_summary_git_printed() {
    let output = format!(
        "{}filename retry.ts\n\tbaseMs: 200,\n{LEO} 12 11\n\tmaxMs: 2500,\n",
        details(LEO, "11 10 2", "Leo", "Give busy servers more time"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    assert_eq!(
        blame,
        Blame {
            runs: vec![run(10, 2, LEO, 11)],
            commits: BTreeMap::from([(
                LEO.parse().unwrap(),
                commit("Leo", "Give busy servers more time")
            )]),
        }
    );
}

#[test]
fn a_commit_seen_before_is_credited_without_its_details_or_path_again() {
    let output = format!(
        "{}filename retry.ts\n\tone\n{}filename retry.ts\n\ttwo\n\
             {LEO} 7 3 1\n\tthree\n",
        details(LEO, "1 1 1", "Leo", "Retry"),
        details(MIA, "2 2 1", "Mia", "Wait"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    assert_eq!(
        blame,
        Blame {
            runs: vec![run(1, 1, LEO, 1), run(2, 1, MIA, 2), run(3, 1, LEO, 7)],
            commits: BTreeMap::from([
                (LEO.parse().unwrap(), commit("Leo", "Retry")),
                (MIA.parse().unwrap(), commit("Mia", "Wait")),
            ]),
        }
    );
}

#[test]
fn a_run_names_the_file_as_it_stood_before_its_commit_changed_it() {
    let output = format!(
        "{}previous {MIA} src/retry.ts\nfilename retry.ts\n\tline\n",
        details(LEO, "1 1 1", "Leo", "Retry"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    assert_eq!(
        blame.runs[0].before,
        Some(FileAtCommit {
            commit: MIA.parse().unwrap(),
            path: "src/retry.ts".to_owned(),
            path_bytes: None,
        })
    );
}

#[test]
fn a_commit_seen_again_still_names_the_file_before_it() {
    let output = format!(
        "{}previous {MIA} retry.ts\nfilename retry.ts\n\tone\n{LEO} 3 3 1\n\tthree\n",
        details(LEO, "1 1 1", "Leo", "Retry"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    assert_eq!(blame.runs[1].before, blame.runs[0].before);
}

#[test]
fn the_file_before_reads_back_as_the_name_git_holds() {
    let output = format!(
        "{}previous {MIA} \"caf\\303\\251 \\\"x\\\".ts\"\nfilename retry.ts\n\tline\n",
        details(LEO, "1 1 1", "Leo", "Retry"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    let before = blame.runs[0].before.as_ref().unwrap();
    assert_eq!(before.path, "café \"x\".ts");
}

#[test]
fn a_quoted_path_reads_back_as_the_name_git_holds() {
    let output = format!(
        "{}filename \"src/we ird\\\"\\tcaf\\303\\251.ts\"\n\tline\n",
        details(LEO, "1 1 1", "Leo", "Retry"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    assert_eq!(blame.runs[0].source_path, "src/we ird\"\tcafé.ts");
    assert_eq!(blame.runs[0].source_path_bytes, None);
}

#[test]
fn a_path_that_is_not_utf8_keeps_its_bytes() {
    let output = format!(
        "{}filename \"caf\\351.ts\"\n\tline\n",
        details(LEO, "1 1 1", "Leo", "Retry"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    assert_eq!(blame.runs[0].source_path, "caf\\xe9.ts");
    assert_eq!(
        blame.runs[0].source_path_bytes,
        Some(b"caf\xe9.ts".to_vec())
    );
}

#[test]
fn a_run_says_when_its_credit_passed_over_an_ignored_commit() {
    let output = format!(
        "{}filename retry.ts\nignored\n\tone\n{}filename retry.ts\nunblamable\n\ttwo\n",
        details(LEO, "1 1 1", "Leo", "Retry"),
        details(MIA, "2 2 1", "Mia", "Reformat"),
    );

    let blame = parse(output.as_bytes()).unwrap();

    let credits: Vec<Credit> = blame.runs.iter().map(|run| run.credit).collect();
    assert_eq!(credits, [Credit::PassedOverIgnored, Credit::Unblamable]);
}

#[test]
fn a_run_whose_commit_never_got_its_details_is_refused() {
    let output = format!("{LEO} 1 1 1\nfilename retry.ts\n\tline\n");

    let error = parse(output.as_bytes()).unwrap_err();

    assert_eq!(error.code, Code::BlameOutput);
}
