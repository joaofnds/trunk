use super::*;

#[test]
fn consecutive_lines_join_into_one_range() {
    let lines = BTreeSet::from([1, 2, 3, 7, 9, 10]);

    assert_eq!(ranges(&lines), [1..=3, 7..=7, 9..=10]);
}

#[test]
fn too_many_ranges_join_into_one_span() {
    let max = u32::try_from(MAX_RANGES).unwrap();
    let lines: BTreeSet<u32> = (0..=max).map(|n| n * 2 + 1).collect();

    let joined: Vec<_> = std::iter::once(1..=max * 2 + 1).collect();
    assert_eq!(ranges(&lines), joined);
}
