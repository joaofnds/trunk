use crate::fetch::preflight;
use crate::test_repo::fixture;

/// What the check makes of a remote with `refspecs`, or nothing when it leaves it out.
pub(super) fn checked(refspecs: &[&str]) -> Option<bool> {
    let (dir, repo) = fixture();
    let mut config = repo.config().unwrap();
    config.set_str("remote.origin.url", "elsewhere").unwrap();
    for refspec in refspecs {
        config
            .set_multivar("remote.origin.fetch", "^none yet$", refspec)
            .unwrap();
    }

    let mut remotes = preflight(dir.path()).unwrap().remotes;
    remotes.pop().map(|remote| remote.writes_only_copies)
}

macro_rules! checks {
    ($($name:ident: $refspecs:expr => $checked:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(checked(&$refspecs), $checked);
        }
    )*};
}

pub(super) use checks;
