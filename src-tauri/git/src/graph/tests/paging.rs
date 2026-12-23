use super::rule_inputs;

#[test]
fn walk_first_batch() {
    let commits = rule_inputs::walk("linear-300-commits", 0, 200).commits;

    assert_eq!(commits.len(), 200);
}

#[test]
fn walk_second_batch() {
    let first = rule_inputs::walk("linear-300-commits", 0, 200).commits;
    let second = rule_inputs::walk("linear-300-commits", 200, 200).commits;

    assert!(!second.is_empty(), "second batch should not be empty");
    assert!(second.len() <= 200);
    assert_ne!(
        first[0].oid, second[0].oid,
        "first OID of batch 1 and batch 2 should differ"
    );
}

#[test]
fn max_columns_pagination() {
    let full = rule_inputs::walk("linear-300-commits", 0, usize::MAX);
    let page1 = rule_inputs::walk("linear-300-commits", 0, 100);
    let page2 = rule_inputs::walk("linear-300-commits", 100, 100);

    assert_eq!(
        full.max_columns, page1.max_columns,
        "max_columns differs: full={} vs page1={}",
        full.max_columns, page1.max_columns
    );
    assert_eq!(
        full.max_columns, page2.max_columns,
        "max_columns differs: full={} vs page2={}",
        full.max_columns, page2.max_columns
    );
}
