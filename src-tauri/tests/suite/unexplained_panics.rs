mod cases;
mod unwraps;

use unwraps::{unexplained_in, unexplained_in_the_workspace};

use cases::finds;

#[test]
fn every_panic_of_shipped_code_says_why_it_cannot_happen() {
    let found = unexplained_in_the_workspace();

    assert!(
        found.is_empty(),
        "an unwrap that fails tells its reader nothing. Hand the failure to the caller, or say \
         in an expect what holds the value there: {found:#?}"
    );
}

const NONE: [usize; 0] = [];

finds! {
    an_unwrap:
        "fn a() {\n b.first().unwrap(); }" gives [2];
    an_unwrap_in_a_step:
        "fn a() {\n b.map(|c| c.parse().unwrap()); }" gives [2];
    an_unwrap_of_what_a_lock_holds:
        "fn a() {\n b.lock().unwrap().first().unwrap(); }" gives [2];
    an_expect_that_says_nothing:
        "fn a() {\n b.first().expect(\"\"); }" gives [2];
    nothing_in_a_lock_another_thread_poisoned:
        "fn a() { b.lock().unwrap(); b.read().unwrap(); b.write().unwrap(); }" gives NONE;
    nothing_in_a_wait_on_such_a_lock:
        "fn a() { b.wait(held).unwrap(); b.wait_while(held, open).unwrap(); }" gives NONE;
    nothing_in_an_expect_with_its_reason:
        "fn a() { b.first().expect(\"the caller checked it\"); }" gives NONE;
    nothing_in_a_method_only_tests_call:
        "impl A { #[cfg(test)] fn a(&self) { self.b.first().unwrap(); } }" gives NONE;
    nothing_only_a_test_build_compiles:
        "#[cfg(test)] mod tests { fn a() { b.first().unwrap(); } }" gives NONE;
}
