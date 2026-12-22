use super::*;

#[test]
fn this_process_runs_the_program_it_was_started_from() {
    let this = executable(std::process::id()).unwrap();

    assert_eq!(
        this.canonicalize().unwrap(),
        std::env::current_exe().unwrap().canonicalize().unwrap()
    );
}
