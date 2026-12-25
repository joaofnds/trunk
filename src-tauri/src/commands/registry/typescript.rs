mod arguments;
#[path = "../../../tests/common/commands.rs"]
#[expect(
    dead_code,
    reason = "the tests that place each command read where it is declared"
)]
mod commands;
mod events;
mod left_out;
mod read_only;
mod replies;

use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use ts_rs::{Config, TS, TypeVisitor};

use self::commands::{Declared, command_sites};
use self::read_only::read_only;
use super::{app, repository};

/// Set by `just command-types`, never by an ordinary test recipe.
const WRITE_VAR: &str = "TRUNK_WRITE_COMMAND_TYPES";

struct Types {
    config: Config,
    visited: HashSet<TypeId>,
    declarations: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
    elsewhere: BTreeMap<String, String>,
    imported: BTreeSet<String>,
}

/// A type as the declaration of `command` writes it.
struct TypeUse<'a> {
    command: &'a str,
    written: &'a str,
}

impl Types {
    fn naming(names: &[(&str, &str)]) -> Self {
        Self {
            config: Config::new().with_large_int("number"),
            visited: HashSet::new(),
            declarations: BTreeMap::new(),
            names: names
                .iter()
                .map(|(written, name)| ((*written).to_owned(), (*name).to_owned()))
                .collect(),
            elsewhere: BTreeMap::new(),
            imported: BTreeSet::new(),
        }
    }

    fn importing_from(self, other: Self) -> Self {
        Self {
            elsewhere: other.declarations,
            ..self
        }
    }

    fn add<T: TS + 'static>(&mut self, written: &str) {
        self.visit::<T>();
        let written = unqualified(&written.replace(' ', ""));
        let taken = self
            .names
            .insert(written, read_only(&T::name(&self.config)));
        assert!(taken.is_none(), "{}", shared_name(&T::name(&self.config)));
    }

    fn name_of(&self, TypeUse { command, written }: TypeUse<'_>) -> &str {
        self.names.get(&unqualified(written)).unwrap_or_else(|| {
            panic!("{command} is written with `{written}`, which the list of its file leaves out")
        })
    }

    fn declare<T: TS + ?Sized>(&mut self) {
        let name = T::ident(&self.config);
        let taken = self
            .declarations
            .insert(name.clone(), declaration::<T>(&self.config));
        assert!(taken.is_none(), "{}", shared_name(&name));
    }

    fn imports<T: TS + ?Sized>(&mut self) -> bool {
        let name = T::ident(&self.config);
        let Some(declared) = self.elsewhere.get(&name) else {
            return false;
        };

        assert_eq!(
            *declared,
            declaration::<T>(&self.config),
            "{}",
            shared_name(&name)
        );
        self.imported.insert(name);
        true
    }
}

const KIND: &str = "
/** What sets one kind of text apart from another, so that a thread's id cannot stand in
 *  for its review's. No value in the window holds it. */
declare const kind: unique symbol;
";

const STILL_ANY_TEXT: [&str; 2] = ["CommitId", "RepoPath"];

fn declaration<T: TS + ?Sized>(config: &Config) -> String {
    let name = T::ident(config);
    let written = T::decl(config);
    if written != format!("type {name} = string;") || STILL_ANY_TEXT.contains(&name.as_str()) {
        return read_only(&written);
    }

    format!("type {name} = string & {{ readonly [kind]: \"{name}\" }};")
}

fn unqualified(written: &str) -> String {
    let mut names = String::new();
    let mut rest = written;
    while let Some((path, after)) = rest.split_once("::") {
        let start = path
            .rfind(|letter: char| !letter.is_alphanumeric() && letter != '_')
            .map_or(0, |before| before + 1);
        names.push_str(&path[..start]);
        rest = after;
    }

    names + rest
}

fn shared_name(name: &str) -> String {
    format!(
        "two Rust types take the name {name} in TypeScript: give one another with #[ts(rename)]"
    )
}

impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if !self.visited.insert(TypeId::of::<T>()) {
            return;
        }

        if T::output_path().is_some() {
            if self.imports::<T>() {
                return;
            }
            self.declare::<T>();
            T::visit_dependencies(self);
        }

        T::visit_generics(self);
    }
}

type Add = fn(&mut Types, &str);

macro_rules! by_signature {
    ($($written:ty),+ $(,)?) => {
        &[$((stringify!($written), Types::add::<$written> as Add)),+]
    };
}
use by_signature;

fn names_a_window_sends() -> Vec<&'static str> {
    [repository::NAMES, app::NAMES].concat()
}

fn declared() -> HashMap<String, Declared> {
    command_sites()
        .into_iter()
        .filter_map(|site| site.declared.ok())
        .map(|command| (command.name.clone(), command))
        .collect()
}

#[expect(
    clippy::disallowed_methods,
    reason = "`just command-types` asks for the files through it"
)]
fn write_requested() -> bool {
    std::env::var_os(WRITE_VAR).is_some()
}

/// A file under `src/lib` written from the Rust types.
struct GeneratedFile {
    name: &'static str,
    contents: String,
}

impl GeneratedFile {
    fn assert_is_current(&self) {
        let Self { name, contents } = self;
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/lib")
            .join(name);
        if write_requested() {
            std::fs::write(&path, contents).unwrap();
        }

        assert!(
            std::fs::read_to_string(&path).unwrap() == *contents,
            "src/lib/{name} no longer matches the Rust types: run `just command-types` and fix what stops compiling"
        );
    }
}

#[test]
fn a_type_is_named_alike_by_its_path_and_by_its_name() {
    assert_eq!(
        unqualified("HashMap<String,trunk_review::anchor::Anchor>"),
        "HashMap<String,Anchor>"
    );
}
