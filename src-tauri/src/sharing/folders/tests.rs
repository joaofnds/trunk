mod refusals;

use super::*;
use refusals::refused;

refused! {
    an_empty_home_is_refused: "", "/data" => no_home();
    a_relative_home_is_refused: "home", "/data" => no_home();
    an_empty_data_folder_is_refused: "/home", "" => no_data();
    a_relative_data_folder_is_refused: "/home", "data" => no_data();
}
