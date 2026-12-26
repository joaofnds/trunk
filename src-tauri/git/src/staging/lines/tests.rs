mod actions;
mod changed_meanwhile;
mod discarding;
mod hunks;
mod link;
mod on_disk;
mod staging;
mod submodule;
mod typechange;
mod unstaging;
mod what_is_left;
#[cfg(target_os = "macos")]
mod while_an_editor_has_the_file_open;
mod while_another_writer_holds_the_repository;
