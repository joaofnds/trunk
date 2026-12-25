use trunk_git::graph::snapshot;
use trunk_git::graph_input::RefVisibility;
use trunk_git::layout_dump;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: graph_probe <repo-path> [hidden-ref-name]...");
        std::process::exit(2);
    };

    let mut visibility = RefVisibility::default();
    for ref_name in args {
        visibility.hidden_refs.insert(ref_name);
    }

    let mut repo = git2::Repository::open(&path).expect("open repository");
    let result = snapshot(&mut repo, &visibility).expect("snapshot");

    print!("{}", layout_dump::render(&result.layout()));
}
