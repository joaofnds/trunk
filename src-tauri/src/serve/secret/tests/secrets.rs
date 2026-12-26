use super::WRITTEN;
use crate::serve::secret::Secret;

pub(super) fn secret() -> Secret {
    Secret::parse(WRITTEN).unwrap()
}

macro_rules! admits {
    ($($name:ident: $target:expr => $admitted:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(secret().admits(&$target), $admitted);
            }
        )*
    };
}

pub(super) use admits;
