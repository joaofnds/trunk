macro_rules! context_cases {
    ($($name:ident: $context:expr,)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn every_hunk_applied_to_the_old_text_gives_the_new_text() {
                let mut generated = Generated::from_seed(1);
                for _ in 0..CASES {
                    let (old, new) = generated.change();

                    let applied = every_hunk_applied(&old, hunks_between(&old, &new, $context));

                    assert_eq!(applied, new, "from {}", old.escape_ascii());
                }
            }

            #[test]
            fn every_hunk_reverted_in_the_new_text_gives_the_old_text() {
                let mut generated = Generated::from_seed(2);
                for _ in 0..CASES {
                    let (old, new) = generated.change();

                    let reverted = every_hunk_reverted(&new, hunks_between(&old, &new, $context));

                    assert_eq!(reverted, old, "from {}", new.escape_ascii());
                }
            }
        }
    )*};
}

pub(super) use context_cases;
