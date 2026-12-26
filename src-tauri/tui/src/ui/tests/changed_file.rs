mod badges;

use trunk_git::status::Change;

use badges::{assert_marked_as_in_the_gui, marks};

marks! {
    a_new_file_is_marked_as_in_the_gui: Change::New,
    a_modified_file_is_marked_as_in_the_gui: Change::Modified,
    a_deleted_file_is_marked_as_in_the_gui: Change::Deleted,
    a_renamed_file_is_marked_as_in_the_gui: Change::Renamed,
    a_file_of_another_type_is_marked_as_in_the_gui: Change::Typechange,
    a_conflicted_file_is_marked_as_in_the_gui: Change::Conflicted,
}
