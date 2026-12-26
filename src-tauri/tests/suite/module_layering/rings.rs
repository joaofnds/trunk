use super::crate_modules::{CrateModules, Source};

macro_rules! modules_form_no_ring {
    ($($name:ident: $root:literal;)*) => {$(
        #[test]
        fn $name() {
            let rings = CrateModules::of($root).rings();

            assert!(
                rings.is_empty(),
                "these imports close a ring, so move what both sides use beneath them: {rings:#?}"
            );
        }
    )*};
}

pub(super) fn path(written: &str) -> Vec<String> {
    written.split("::").map(str::to_owned).collect()
}

pub(super) fn rings_of<const N: usize>(
    modules: &[&str],
    imports: [(&str, &str); N],
) -> Vec<String> {
    let source = Source {
        modules: modules.iter().map(|module| path(module)).collect(),
        imports: imports.map(|(from, to)| (path(from), path(to))).into(),
    };

    CrateModules::importing(&source).rings()
}

macro_rules! code_names_paths {
    ($($name:ident: $source:literal in $module:literal names $paths:expr;)*) => {$(
        #[test]
        fn $name() {
            let named: Vec<String> = names_in($source.parse().unwrap(), &path($module))
                .iter()
                .map(|path| path.join("::"))
                .collect();

            assert_eq!(named, $paths);
        }
    )*};
}

pub(super) use {code_names_paths, modules_form_no_ring};
