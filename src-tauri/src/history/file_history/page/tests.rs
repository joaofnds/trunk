use super::*;

#[test]
fn a_page_with_older_changes_behind_it_says_so() {
    let page = Page { skip: 1, limit: 2 };

    assert_eq!(page.of(vec![9, 8, 7, 6]), (vec![8, 7], true));
}

#[test]
fn the_page_that_reaches_the_first_change_has_none_behind_it() {
    let page = Page { skip: 1, limit: 2 };

    assert_eq!(page.of(vec![9, 8, 7]), (vec![8, 7], false));
}

#[test]
fn a_page_reads_one_change_past_its_end() {
    let page = Page { skip: 1, limit: 2 };

    assert_eq!(page.read_to(), 4);
}
