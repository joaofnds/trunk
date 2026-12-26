use crate::commands::Parameter;

pub(super) fn is_an_activity_lease(parameter: &Parameter) -> bool {
    parameter.written.rsplit("::").next() == Some("Activity")
}
