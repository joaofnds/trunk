mod on_disk;

use std::ffi::OsStr;
use std::fs;

use super::{hash_file, open_regular, same_file};
use on_disk::{NAME, OnDisk};

#[test]
fn a_file_nobody_touched_is_the_same() {
    let disk = OnDisk::holding("shown");

    assert!(same_file(&disk.metadata(), &disk.metadata()));
}

#[test]
fn another_file_with_the_same_text_and_time_is_not_the_same() {
    let disk = OnDisk::holding("shown");
    let before = disk.metadata();
    disk.keeping_its_time(|| disk.replace_with_a_copy());

    assert!(!same_file(&before, &disk.metadata()));
}

#[test]
fn a_file_that_grew_within_the_clocks_step_is_not_the_same() {
    let disk = OnDisk::holding("shown");
    let before = disk.metadata();
    disk.keeping_its_time(|| fs::write(disk.path(), "shown and saved").unwrap());

    assert!(!same_file(&before, &disk.metadata()));
}

#[test]
fn a_file_saved_later_with_as_many_letters_is_not_the_same() {
    let disk = OnDisk::holding("shown");
    let before = disk.metadata();
    disk.set_modified_a_second_later();

    assert!(!same_file(&before, &disk.metadata()));
}

#[test]
fn a_file_made_read_only_is_not_the_same() {
    let disk = OnDisk::holding("shown");
    let before = disk.metadata();
    let mut permissions = fs::metadata(disk.path()).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(disk.path(), permissions).unwrap();

    assert!(!same_file(&before, &disk.metadata()));
}

#[test]
fn a_file_saved_since_it_was_read_does_not_open() {
    let disk = OnDisk::holding("shown");
    let before = disk.metadata();
    fs::write(disk.path(), "shown and saved").unwrap();

    let opened = open_regular(&disk.folder(), OsStr::new(NAME), &before);

    assert!(opened.is_err());
}

#[test]
fn two_texts_of_one_length_have_hashes_of_their_own() {
    assert_ne!(
        hash_file(&b"shown"[..], 5).unwrap(),
        hash_file(&b"saved"[..], 5).unwrap()
    );
}
