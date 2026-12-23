//! Renders one frame of a repository's screen without a terminal, for a reviewer to
//! look at: `cargo run --example frame -- <repo> <width> <height> [html|text] [keys]`.
//!
//! `keys` are applied before the frame is drawn: `j` `k` `g` `G` move, `h` and `l`
//! focus the pane beside, `t` and `T` cycle the panes right and left, `[` and `]`
//! toggle the sidebar and the detail pane, `J` and `K` step through the files, `}`
//! and `{` through the hunks, `o` opens, `b` goes back, `q` closes
//! and `?` lists the keys.

use std::path::Path;
use std::process::ExitCode;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use trunk_git::environment::Environment;
use trunk_tui::app::{Action, App, Motion};
use trunk_tui::clock;
use trunk_tui::loader::Repo;
use trunk_tui::rails::Glyphs;
use trunk_tui::{loader, terminal, ui};

mod html;
mod sprite;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [repo, width, height, rest @ ..] = args.as_slice() else {
        eprintln!("usage: frame <repo> <width> <height> [html|text] [keys]");
        return ExitCode::FAILURE;
    };
    let (Ok(width), Ok(height)) = (width.parse::<u16>(), height.parse::<u16>()) else {
        eprintln!("frame: width and height are numbers of cells");
        return ExitCode::FAILURE;
    };
    let format = rest.first().map_or("text", String::as_str);
    let keys = rest.get(1).map_or("", String::as_str);

    let (mut app, repository) = match loader::open(Path::new(repo)) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("frame: {error}");
            return ExitCode::FAILURE;
        }
    };
    #[expect(clippy::disallowed_methods, reason = "this example starts here")]
    let environment = Environment::of_this_process();
    app.glyphs = terminal::from_env(|name| environment.text(name)).unwrap_or(Glyphs::Box);
    press(&mut app, &repository, keys, height);

    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test backend");
    let now_minute = clock::minute_of(clock::since_epoch());
    terminal
        .draw(|frame| ui::draw(frame, &mut app, now_minute))
        .expect("test backend");
    let buffer = terminal.backend().buffer();
    if format == "html" {
        print!("{}", html::page(buffer));
    } else {
        print!("{}", text(buffer));
    }

    ExitCode::SUCCESS
}

/// Applies the action each of `keys` stands for, reading what it wants shown before the
/// next one.
fn press(app: &mut App, repository: &Repo, keys: &str, height: u16) {
    let page = usize::from(height.saturating_sub(3));

    for action in keys.chars().filter_map(action) {
        app.apply(action, page);
        repository.show_wanted(app);
    }
    repository.show_wanted(app);
}

const fn action(key: char) -> Option<Action> {
    Some(match key {
        'j' => Action::Move(Motion::Down),
        'k' => Action::Move(Motion::Up),
        'g' => Action::Move(Motion::Top),
        'G' => Action::Move(Motion::Bottom),
        't' => Action::NextPane,
        'h' => Action::FocusLeft,
        'l' => Action::FocusRight,
        'T' => Action::PreviousPane,
        '[' => Action::ToggleSidebar,
        ']' => Action::ToggleDetail,
        'o' => Action::Open,
        '?' => Action::Help,
        'J' => Action::NextFile,
        'K' => Action::PreviousFile,
        '}' => Action::NextHunk,
        '{' => Action::PreviousHunk,
        'b' => Action::Back,
        'q' => Action::Close,
        _ => return None,
    })
}

fn text(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::new();
    for y in 0..area.height {
        let line: String = (0..area.width).map(|x| buffer[(x, y)].symbol()).collect();
        out.push_str(line.trim_end());
        out.push('\n');
    }

    out
}
