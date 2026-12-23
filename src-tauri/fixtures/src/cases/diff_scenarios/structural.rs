//! Changes to whole files: moved, renamed, copied, binary, very long.

use std::fmt::Write as _;

use super::Scenarios;

pub(super) fn play(s: &mut Scenarios) {
    add_files(s);
    move_a_function(s);
    rename_a_file(s);
    copy_a_file(s);
    change_a_binary_file(s);
    change_an_image(s);
    edit_both_ends_of_a_large_file(s);
    change_line_endings(s);
    add_and_bump_a_submodule(s);
}

fn add_files(s: &mut Scenarios) {
    s.repo.write(
        "code/pipeline.go",
        &format!("package main\n\nimport (\n\t\"fmt\"\n\t\"io\"\n)\n\n{PIPELINE_STAGES}"),
    );
    s.repo.write(
        "code/util.ts",
        "export function clamp(v: number, lo: number, hi: number): number {\n\treturn Math.min(Math.max(v, lo), hi);\n}\n\nexport function lerp(a: number, b: number, t: number): number {\n\treturn a + (b - a) * clamp(t, 0, 1);\n}\n",
    );
    s.repo.write_bytes("assets/blob.bin", &blob_bytes());
    s.repo.write_bytes("assets/icon.png", RED_PNG);
    let mut generated = String::new();
    for n in 1..=8000 {
        writeln!(generated, "line {n:05}: a steady unchanged payload row")
            .expect("writing to a String cannot fail");
    }
    s.repo.write("code/generated.txt", &generated);
    s.repo.write(
        "docs/endings.txt",
        "alpha line kept clean\nbeta line kept clean\ngamma line kept clean\n",
    );
    s.commit(
        "add files for the structural scenarios",
        "Setup only: the scenarios below mutate these files.",
        &[
            "code/pipeline.go",
            "code/util.ts",
            "assets/blob.bin",
            "assets/icon.png",
            "code/generated.txt",
            "docs/endings.txt",
        ],
    );
}

fn move_a_function(s: &mut Scenarios) {
    let stages: Vec<&str> = PIPELINE_STAGES.split("\n\n").collect();
    let stage_parse = format!("{}\n", stages[0]);
    s.edit("code/pipeline.go", &format!("{stage_parse}\n"), "");
    s.edit(
        "code/pipeline.go",
        stages[2],
        &format!("{}\n\n{}", stages[2], stage_parse.trim_end_matches('\n')),
    );
    s.commit(
        "go: move a function to the bottom of the file, unchanged",
        "Moved-code scenario: stageParse moves verbatim from top to bottom.\nTools with move detection show it as a move; others show a full\ndelete plus a full add.",
        &["code/pipeline.go"],
    );
}

fn rename_a_file(s: &mut Scenarios) {
    s.repo.mv("code/util.ts", "code/math-util.ts");
    s.edit("code/math-util.ts", "clamp(t, 0, 1)", "clamp(t, 0.0, 1.0)");
    s.commit(
        "ts: rename a file and edit one line",
        "Rename scenario: similarity detection should show one renamed file\nwith a one-line edit, not a delete plus an add.",
        &["code/math-util.ts"],
    );
}

fn copy_a_file(s: &mut Scenarios) {
    let copy = std::fs::read_to_string(s.repo.path().join("code/math-util.ts"))
        .expect("read the renamed file")
        .replace("export function clamp", "export function clampCopy");
    s.repo.write("code/math-util-copy.ts", &copy);
    s.commit(
        "ts: copy a file and tweak one identifier",
        "Copy scenario: with copy detection on, tools show a copied file with\na small edit; most show a plain new file.",
        &["code/math-util-copy.ts"],
    );
}

fn change_a_binary_file(s: &mut Scenarios) {
    let mut reversed = blob_bytes();
    reversed.reverse();
    s.repo.write_bytes("assets/blob.bin", &reversed);
    s.commit(
        "bin: change a binary blob",
        "Binary scenario: the diff should say binary changed (ideally with\nsizes), never dump bytes.",
        &["assets/blob.bin"],
    );
}

fn change_an_image(s: &mut Scenarios) {
    s.repo.write_bytes("assets/icon.png", BLUE_PNG);
    s.commit(
        "img: change an image's pixels",
        "Image scenario: rich viewers show before/after thumbnails; text\nviewers say binary changed (open issue TRUNK-11).",
        &["assets/icon.png"],
    );
}

fn edit_both_ends_of_a_large_file(s: &mut Scenarios) {
    s.edit(
        "code/generated.txt",
        "line 00002: a steady unchanged payload row",
        "line 00002: an edited payload row near the top",
    );
    s.edit(
        "code/generated.txt",
        "line 07999: a steady unchanged payload row",
        "line 07999: an edited payload row near the bottom",
    );
    s.commit(
        "big: edit both ends of an 8000-line file",
        "Large-file scenario: two small hunks far apart; the view must stay\nresponsive and both hunks must be reachable.",
        &["code/generated.txt"],
    );
}

fn change_line_endings(s: &mut Scenarios) {
    s.repo.write(
        "docs/endings.txt",
        "alpha line kept clean\r\nbeta line grew a trailing space \r\ngamma line kept clean\r\n",
    );
    s.commit(
        "ws: flip line endings to CRLF and add a trailing space",
        "Invisibles scenario: every line changes by ending alone; one line also\ngains a trailing space. Good views mark the invisibles instead of\nshowing three identical-looking pairs.",
        &["docs/endings.txt"],
    );
}

fn add_and_bump_a_submodule(s: &mut Scenarios) {
    s.repo
        .gitlink("vendor/dep", "1111111111111111111111111111111111111111");
    s.commit_index(
        "sub: add a submodule pointer",
        "Setup only: a gitlink entry, no real submodule checkout.",
    );
    s.repo
        .gitlink("vendor/dep", "2222222222222222222222222222222222222222");
    s.commit_index(
        "sub: bump the submodule pointer",
        "Submodule scenario: the diff should show a subproject commit change,\nideally with both short OIDs visible.",
    );
}

fn blob_bytes() -> Vec<u8> {
    (0..=255u8).cycle().take(256 * 8).collect()
}

const PIPELINE_STAGES: &str = "func stageParse(input []byte) (Ast, error) {
\ttree, err := parse(input)
\tif err != nil {
\t\treturn Ast{}, fmt.Errorf(\"parse: %w\", err)
\t}
\treturn tree, nil
}

func stageCheck(tree Ast) error {
\tfor _, node := range tree.Nodes {
\t\tif err := check(node); err != nil {
\t\t\treturn err
\t\t}
\t}
\treturn nil
}

func stageEmit(tree Ast, out io.Writer) error {
\tfor _, node := range tree.Nodes {
\t\tif err := emit(node, out); err != nil {
\t\t\treturn err
\t\t}
\t}
\treturn nil
}
";

/// A PNG of one red pixel.
const RED_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x38, 0x21, 0x27, 0x07,
    0x00, 0x02, 0xb6, 0x01, 0x05, 0x34, 0xa6, 0x75, 0xaa, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// A PNG of one blue pixel.
const BLUE_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x90, 0x93, 0x3b, 0x01,
    0x00, 0x01, 0x62, 0x01, 0x05, 0x11, 0x1b, 0xa3, 0x21, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];
