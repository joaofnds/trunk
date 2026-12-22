use std::io;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use super::how_it_closed;
use crate::app::EditorFailure;
use crate::fake_editor::exited_with;

macro_rules! closed_cases {
        ($($name:ident: $status:expr => $closed:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(how_it_closed($status), $closed);
            }
        )*};
    }

closed_cases! {
    an_editor_that_exits_with_success_closed_well: Ok(exited_with(0)) => Ok(()),
    an_editor_that_exits_with_a_failure_closed_with_it:
        Ok(exited_with(1)) => Err(EditorFailure::Exit(exited_with(1))),
    an_editor_a_signal_ended_closed_with_it:
        Ok(ExitStatus::from_raw(9)) => Err(EditorFailure::Exit(ExitStatus::from_raw(9))),
    an_editor_that_would_not_start_says_why:
        Err(io::Error::other("no sh")) => Err(EditorFailure::Start("no sh".to_owned())),
}
