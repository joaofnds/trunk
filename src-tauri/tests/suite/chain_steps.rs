mod cases;
mod steps;

use steps::{misused_steps_in, misused_steps_in_the_workspace};

use cases::finds;

#[test]
fn every_step_of_a_shipped_chain_only_transforms_a_value() {
    let found = misused_steps_in_the_workspace();

    assert!(
        found.is_empty(),
        "a chain transforms values, and a loop takes the effects and the choices. Write a loop, \
         give the choice a function of its own, or ask a condition about something else with an \
         if: {found:#?}"
    );
}

const NONE: [&str; 0] = [];

finds! {
    a_choice:
        "fn a() { b.map(|c| if c { 1 } else { 2 }); }" gives ["map chooses"];
    a_choice_by_pattern:
        "fn a() { b.filter_map(|c| match c { _ => None }); }" gives ["filter_map chooses"];
    a_choice_that_leaves_early:
        "fn a() { b.any(|c| { let Some(d) = c else { return false; }; d }); }"
        gives ["any chooses"];
    an_assignment_to_a_value_outside:
        "fn a() { let mut last = 0; b.map(|c| { last = c; c }); }" gives ["map changes last"];
    a_count_kept_outside:
        "fn a() { let mut seen = 0; b.map(|c| { seen += 1; c }); }" gives ["map changes seen"];
    an_entry_of_a_list_outside:
        "fn a() { b.map(|c| { *found.get_mut(c).unwrap() += 1; c }); }"
        gives ["map changes found"];
    a_list_grown_outside:
        "fn a() { let mut found = vec![]; b.map(|c| found.push(c)); }"
        gives ["map changes found"];
    a_field_of_its_owner:
        "impl A { fn a(&mut self) { b.map(|c| { self.seen += 1; c }); } }"
        gives ["map changes self"];
    a_value_lent_to_be_changed:
        "fn a() { b.map(|c| read(c, &mut seen)); }" gives ["map changes seen"];
    a_value_outside_that_is_borrowed_to_be_changed:
        "fn a() { b.map(|c| parser.as_mut().map(|d| d.read(c))); }"
        gives ["map changes parser"];
    a_step_that_is_a_loop:
        "fn a() { b.for_each(drop); }" gives ["for_each is a loop"];
    a_filter_that_never_looks_at_its_value:
        "fn a() { b.filter(|_| open); }" gives ["filter ignores its value"];
    a_step_of_a_chain_in_a_step:
        "fn a() { b.map(|c| c.map(|d| if d { 1 } else { 2 })); }" gives ["map chooses"];
    nothing_in_a_plain_transformation:
        "fn a() { b.filter(|c| c.open).map(|c| c.name); }" gives NONE;
    nothing_in_a_change_of_the_steps_own_value:
        "fn a() { b.map(|c| { let mut d = vec![]; d.push(c); d }); }" gives NONE;
    nothing_in_an_entry_it_only_hands_on:
        "fn a() { b.and_then(|c| found.get_mut(c)); }" gives NONE;
    nothing_in_a_named_choice:
        "fn a() { b.map(shown); }" gives NONE;
    nothing_in_the_words_for_a_failure:
        "fn a() { b.map_err(|c| match c { _ => c }); }" gives NONE;
    nothing_only_a_test_build_compiles:
        "#[cfg(test)] mod tests { fn a() { b.filter(|_| open); } }" gives NONE;
}
