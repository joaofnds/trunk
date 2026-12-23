use super::super::Store;
use super::*;
use std::collections::HashSet;
use tempfile::TempDir;

fn store_with_reviews(ids: &[&str]) -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store = super::super::open(dir.path()).unwrap();
    store
        .write(|tx| {
            for id in ids {
                tx.run(
                    "INSERT INTO reviews (id, repo_path, title, created_at, updated_at)
                         VALUES (?1, '/repo', 't', 0, 0)",
                    [id],
                )?;
            }
            Ok(())
        })
        .unwrap();
    (dir, store)
}

#[test]
fn normalizes_crockford_confusables() {
    assert_eq!(normalize("il o"), "110");
    assert_eq!(normalize("3f7k2qab"), "3F7K2QAB");
    assert_eq!(normalize("  3f7k-2qab  "), "3F7K2QAB");
}

#[test]
fn mints_ids_of_the_declared_length_from_the_alphabet() {
    let id = mint();

    assert_eq!(id.len(), ID_LEN);
    assert!(
        id.bytes().all(|b| ALPHABET.contains(&b)),
        "every character must be in the Crockford alphabet, got {id}",
    );
    assert_eq!(
        normalize(&id),
        id,
        "a minted id must already be in canonical form",
    );
}

#[test]
fn ten_thousand_mints_produce_no_duplicate() {
    let minted: HashSet<String> = (0..10_000).map(|_| mint()).collect();

    assert_eq!(minted.len(), 10_000, "a duplicate id was minted");
}

#[test]
fn regenerates_on_unique_conflict() {
    let (_dir, store) = store_with_reviews(&["TAKENID1"]);
    let mut candidates = ["TAKENID1", "TAKENID1", "FREEID22"].into_iter();

    let id = store
        .read(|conn| {
            mint_unique_with(conn, IdKind::Review, || {
                candidates.next().unwrap().to_string()
            })
        })
        .unwrap();

    assert_eq!(
        id, "FREEID22",
        "a candidate already in the table must be discarded, not returned",
    );
}
