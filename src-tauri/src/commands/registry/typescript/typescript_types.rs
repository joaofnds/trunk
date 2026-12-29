use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use ts_rs::{Config, TS, TypeVisitor};

use super::read_only::read_only;

pub(super) const KIND: &str = "
/** What sets one kind of text apart from another, so that a thread's id cannot stand in
 *  for its review's. No value in the window holds it. */
declare const kind: unique symbol;
";

const STILL_ANY_TEXT: [&str; 3] = ["CommitId", "RefName", "RepoPath"];

pub(super) struct Types {
    pub(super) config: Config,
    visited: HashSet<TypeId>,
    pub(super) declarations: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
    elsewhere: BTreeMap<String, String>,
    pub(super) imported: BTreeSet<String>,
}

pub(super) struct TypeUse<'a> {
    pub(super) command: &'a str,
    pub(super) written: &'a str,
}

impl Types {
    pub(super) fn naming(names: &[(&str, &str)]) -> Self {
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

    pub(super) fn importing_from(self, other: Self) -> Self {
        Self {
            elsewhere: other.declarations,
            ..self
        }
    }

    pub(super) fn add<T: TS + 'static>(&mut self, written: &str) {
        self.visit::<T>();
        let written = unqualified(&written.replace(' ', ""));
        let taken = self
            .names
            .insert(written, read_only(&T::name(&self.config)));
        assert!(taken.is_none(), "{}", shared_name(&T::name(&self.config)));
    }

    pub(super) fn name_of(&self, TypeUse { command, written }: TypeUse<'_>) -> &str {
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

fn declaration<T: TS + ?Sized>(config: &Config) -> String {
    let name = T::ident(config);
    let written = T::decl(config);
    if written != format!("type {name} = string;") || STILL_ANY_TEXT.contains(&name.as_str()) {
        return read_only(&written);
    }

    format!("type {name} = string & {{ readonly [kind]: \"{name}\" }};")
}

pub(super) fn unqualified(written: &str) -> String {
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

pub(super) type Add = fn(&mut Types, &str);

macro_rules! by_signature {
    ($($written:ty),+ $(,)?) => {
        &[$((stringify!($written), Types::add::<$written> as Add)),+]
    };
}

pub(super) use by_signature;
