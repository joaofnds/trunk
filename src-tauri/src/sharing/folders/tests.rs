use super::*;

macro_rules! refused {
    ($($name:ident: $home:expr, $data:expr => $why:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let refusal = Folders::try_from(Named {
                    home: $home.into(),
                    data: $data.into(),
                })
                .unwrap_err();

                assert_eq!(refusal, $why);
            }
        )*
    };
}

refused! {
    an_empty_home_is_refused: "", "/data" => no_home();
    a_relative_home_is_refused: "home", "/data" => no_home();
    an_empty_data_folder_is_refused: "/home", "" => no_data();
    a_relative_data_folder_is_refused: "/home", "data" => no_data();
}
