use super::shown::{added, highlighted, new_side, syntax_classes};
use crate::file_diff::highlighting::SYNTAX_LOOKBACK_LINES;

/// A method whose parameters and body stand on lines of their own, as most do.
const METHOD: &str = "\tprivate async mayRemove(\n\t\tremover: Granter,\n\t): Promise<boolean> {\n\t\tconst grants = await this.grantsOf(remover);\n\n\t\treturn grants.mayRemove(remover.role);\n\t}\n\n";

/// The classes of the last line that reads `line` in `text`, when it is all a diff shows.
fn classes_alone(path: &str, text: &str, line: &str) -> Vec<String> {
    let number = text
        .lines()
        .collect::<Vec<_>>()
        .iter()
        .rposition(|l| *l == line);
    let number = u32::try_from(number.expect("the line is in the text") + 1).unwrap();
    let lines = highlighted(path, [vec![added(number, line)]], new_side(text));

    syntax_classes(&lines[0])
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn assert_statement_coloured(above: &str) {
    let text = format!("{above}{}}}\n", METHOD.repeat(60));

    let classes = classes_alone(
        "members.ts",
        &text,
        "\t\treturn grants.mayRemove(remover.role);",
    );

    assert_eq!(
        classes,
        [
            "syn-keyword",
            "syn-variable",
            "syn-function",
            "syn-variable",
            "syn-property"
        ]
    );
}

#[test]
fn colours_a_statement_in_a_long_class() {
    assert_statement_coloured("export class MembersService {\n");
}

#[test]
fn colours_a_statement_in_a_long_function_whose_parameters_span_lines() {
    let text = format!(
        "export async function load(\n\tid: string,\n): Promise<void> {{\n{}\tif (id) return;\n}}\n",
        "\tawait read(id);\n".repeat(400)
    );

    assert_eq!(
        classes_alone("load.ts", &text, "\tif (id) return;"),
        ["syn-keyword", "syn-variable", "syn-keyword"]
    );
}

#[test]
fn colours_code_below_a_window_that_starts_on_a_closing_tag() {
    let page = "function Page() {\n\treturn (\n\t\t<div\n\t\t\tid=\"page\"\n\t\t>\n";
    let rest = "\t\t</div>\n\t);\n}\n\nfunction count(n) {\n";
    let below = usize::try_from(SYNTAX_LOOKBACK_LINES).unwrap() - rest.lines().count();
    let text = format!(
        "{page}{}{rest}{}\treturn 3;\n}}\n",
        "\t\t\t<hr />\n".repeat(400),
        "\tn += 1;\n".repeat(below)
    );

    assert_eq!(
        classes_alone("Page.jsx", &text, "\treturn 3;"),
        ["syn-keyword", "syn-number"]
    );
}

#[test]
fn colours_a_statement_below_a_quoted_comment_marker() {
    assert_statement_coloured("const SOURCES = \"src/*\";\n\nexport class MembersService {\n");
}

#[test]
fn colours_a_statement_below_a_marker_in_a_line_comment() {
    assert_statement_coloured("// reads src/* and `\nexport class MembersService {\n");
}

#[test]
fn colours_a_statement_below_unindented_text_in_a_string() {
    let query = format!("\tstatic QUERY = `\n{}\\`\n`;\n\n", "SELECT {\n".repeat(9));

    assert_statement_coloured(&format!("export class MembersService {{\n{query}"));
}

#[test]
fn colours_a_statement_below_a_long_string_the_window_starts_in() {
    let text = format!(
        "export class MembersService {{\n\tstatic QUERY = `\n{}`;\n\n{METHOD}}}\n",
        "SELECT 1;\n".repeat(400)
    );

    assert_eq!(
        classes_alone(
            "members.ts",
            &text,
            "\t\tconst grants = await this.grantsOf(remover);"
        ),
        [
            "syn-keyword",
            "syn-variable",
            "syn-keyword",
            "syn-variable",
            "syn-function",
            "syn-variable"
        ]
    );
}

#[test]
fn colours_a_script_below_a_lone_marker_in_the_markup() {
    let text = format!(
        "Reads every src/*\n<script>\n{}return 1;\n</script>\n",
        "total += 1;\n".repeat(400)
    );

    assert_eq!(
        classes_alone("index.html", &text, "return 1;"),
        ["syn-keyword", "syn-number"]
    );
}

#[test]
fn colours_a_line_of_a_long_template_string_as_a_string() {
    let text = format!(
        "const query = `\n{}return 1;\n`;\n",
        "select 1;\n".repeat(400)
    );

    assert_eq!(
        classes_alone("query.ts", &text, "return 1;"),
        ["syn-string"]
    );
}

#[test]
fn colours_a_line_of_a_long_docstring_as_a_comment() {
    let text = format!(
        "def total():\n    \"\"\"\n{}    return 1\n    \"\"\"\n",
        "    It adds.\n".repeat(400)
    );

    assert_eq!(
        classes_alone("total.py", &text, "    return 1"),
        ["syn-comment"]
    );
}

#[test]
fn colours_code_below_a_docstring_that_closed() {
    let text = format!(
        "\"\"\"\nTotals.\n\"\"\"\n\n{}def total(): return 1\n",
        "count = 1\n".repeat(400)
    );

    let classes = classes_alone("total.py", &text, "def total(): return 1");

    assert!(
        classes.contains(&"syn-keyword".to_owned()),
        "got {classes:?}"
    );
}

#[test]
fn colours_a_key_in_a_long_json_object() {
    let text = format!("{{\n{}  \"last\": 1\n}}\n", "  \"key\": 1,\n".repeat(400));

    assert_eq!(
        classes_alone("package.json", &text, "  \"last\": 1"),
        ["syn-property", "syn-number"]
    );
}
