mod cases;
mod numbers;

use numbers::{unnamed_in, unnamed_in_the_workspace};

use cases::finds;

#[test]
fn every_number_of_shipped_code_has_a_name() {
    let found = unnamed_in_the_workspace();

    assert!(
        found.is_empty(),
        "a bare number does not say what it counts or where it comes from. Give it a const, a \
         field or a place in a table: {found:#?}"
    );
}

const NONE: [&str; 0] = [];

finds! {
    a_number_handed_over:
        "fn a() {\n b.take(4096); }" gives ["2: 4096"];
    a_number_compared_with:
        "fn a() {\n if b < 4 { c(); } }" gives ["2: 4"];
    a_number_below_zero:
        "fn a() {\n b(-1.5); }" gives ["2: 1.5"];
    a_number_held_in_a_variable:
        "fn a() {\n let b = 7; }" gives ["2: 7"];
    a_number_inside_a_field_that_works_it_out:
        "fn a() {\n B { c: d / 5 } }" gives ["2: 5"];
    nothing_in_a_constant:
        "const A: u32 = 4 * 60; fn b() { const C: u32 = 5; }" gives NONE;
    nothing_in_a_constant_of_a_type:
        "impl A { const B: u32 = 47; }" gives NONE;
    nothing_in_a_field:
        "fn a() { B { c: 64, d: Duration::from_secs(5) } }" gives NONE;
    nothing_in_a_list_or_a_buffer:
        "fn a() { let b = [3, 4]; let c = (5, 'd'); let e = [0; 4096]; }" gives NONE;
    nothing_a_match_lists:
        "fn a() { match b { 'c' => Ok(7), D => 3, _ => lane(5) } }" gives NONE;
    a_number_a_match_works_with:
        "fn a() {\n match b { c if c > 9 => d * 5, _ => 0 } }" gives ["2: 9", "2: 5"];
    nothing_in_a_type_or_a_pattern:
        "fn a(b: [u8; 32]) { match c { 403 => d(), 10..=19 => e(), _ => f() } }" gives NONE;
    nothing_every_reader_knows:
        "fn a() { b(0, 1, 2, 100, 1_000, 0.0); }" gives NONE;
    nothing_in_a_file_mode:
        "fn a() { b(mode & 0o777 | 0o444); }" gives NONE;
    nothing_only_a_test_build_compiles:
        "#[cfg(test)] mod tests { fn a() { b(40); } }" gives NONE;
}
