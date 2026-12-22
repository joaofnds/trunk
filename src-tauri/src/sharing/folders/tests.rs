use super::*;

macro_rules! refused {
    ($($name:ident: $home:expr, $data:expr => $why:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let refusal = Folders::new($home.into(), $data.into()).unwrap_err();

                assert_eq!(refusal, $why);
            }
        )*
    };
}

refused! {
    an_empty_home_is_refused: "", "/data" => NO_HOME;
    a_relative_home_is_refused: "home", "/data" => NO_HOME;
    an_empty_data_folder_is_refused: "/home", "" => NO_DATA;
    a_relative_data_folder_is_refused: "/home", "data" => NO_DATA;
}
