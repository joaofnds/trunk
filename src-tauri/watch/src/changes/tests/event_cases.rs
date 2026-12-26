macro_rules! a_read {
    ($($name:ident: $access:expr,)*) => {$(
        #[test]
        fn $name() {
            let event = Event::new(EventKind::Access($access)).add_path("/repo/a".into());

            assert_eq!(Changes::of(Ok(event)), None);
        }
    )*};
}

macro_rules! a_write {
    ($($name:ident: $kind:expr,)*) => {$(
        #[test]
        fn $name() {
            let event = Event::new($kind).add_path("/repo/a".into());

            assert_eq!(Changes::of(Ok(event)), Some(paths(&["/repo/a"])));
        }
    )*};
}

pub(super) use {a_read, a_write};
