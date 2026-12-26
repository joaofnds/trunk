macro_rules! in_the_git_dir {
    ($($name:ident: $relative:literal => $kind:expr,)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(kind_in_git_dir($relative), $kind);
            }
        )*
    };
}

macro_rules! in_the_common_dir_of_a_linked_worktree {
    ($($name:ident: $relative:literal => $kind:expr,)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(kind_in_common_dir_of_a_linked_worktree($relative), $kind);
            }
        )*
    };
}

pub(super) use {in_the_common_dir_of_a_linked_worktree, in_the_git_dir};
