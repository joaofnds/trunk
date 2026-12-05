//! The editor git would open, and the command that opens a file in it at a line.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use git2::{ErrorCode, Repository};

/// Where git looks for the editor, in the order it looks (git-var(1)).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub git_editor: Option<String>,
    pub core_editor: Option<String>,
    pub visual: Option<String>,
    pub editor: Option<String>,
}

impl Settings {
    /// Reads `core.editor` from `repo`'s configuration, and the rest from `environment`,
    /// which looks a variable up by name.
    ///
    /// # Errors
    ///
    /// Returns git's error when the configuration will not read, as git itself stops
    /// rather than choose an editor without it.
    pub fn read(
        repo: &Repository,
        environment: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, git2::Error> {
        let core_editor = match repo.config()?.snapshot()?.get_str("core.editor") {
            Ok(editor) => Some(editor.to_owned()),
            Err(error) if error.code() == ErrorCode::NotFound => None,
            Err(error) => return Err(error),
        };

        Ok(Self {
            git_editor: environment("GIT_EDITOR"),
            core_editor,
            visual: environment("VISUAL"),
            editor: environment("EDITOR"),
        })
    }

    /// The first editor set, or vi when none is.
    #[must_use]
    pub fn chosen(self) -> Program {
        let setting = self
            .git_editor
            .or(self.core_editor)
            .or(self.visual)
            .or(self.editor);

        Program(setting.unwrap_or_else(|| "vi".to_owned()))
    }
}

/// The editor program a setting names, a shell command that the file to open follows.
#[derive(Debug)]
pub struct Program(String);

impl Program {
    /// The command that opens `file` in this editor, at `line` where the editor is known
    /// to take one. It runs as git runs an editor, through `/bin/sh` rather than whichever
    /// `sh` comes first on the path, so a setting with arguments works and the file stays
    /// one argument.
    #[must_use]
    pub fn command(&self, file: &Path, line: Option<u32>) -> Command {
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(format!("{} \"$@\"", self.0))
            .arg(&self.0)
            .args(self.arguments(file, line));

        command
    }

    fn arguments(&self, file: &Path, line: Option<u32>) -> Vec<OsString> {
        let Some(line) = line else {
            return vec![file.into()];
        };

        match self.line_form() {
            LineForm::Plus => vec![format!("+{line}").into(), file.into()],
            LineForm::Suffix => vec![with_line(file, line)],
            LineForm::Goto => vec!["--goto".into(), with_line(file, line)],
            LineForm::Unknown => vec![file.into()],
        }
    }

    fn line_form(&self) -> LineForm {
        let program = self
            .0
            .split_whitespace()
            .next()
            .and_then(|word| Path::new(word).file_name())
            .and_then(OsStr::to_str);

        match program {
            Some(
                "vi" | "vim" | "nvim" | "view" | "emacs" | "emacsclient" | "nano" | "pico"
                | "micro" | "kak",
            ) => LineForm::Plus,
            Some("hx" | "helix") => LineForm::Suffix,
            Some("code" | "code-insiders" | "codium" | "cursor" | "windsurf") => LineForm::Goto,
            _ => LineForm::Unknown,
        }
    }
}

/// How an editor takes the line to open a file at.
enum LineForm {
    /// `+N file`.
    Plus,
    /// `file:N`.
    Suffix,
    /// `--goto file:N`.
    Goto,
    /// Not known, so the file opens without a line rather than with an argument the
    /// editor might read as another file.
    Unknown,
}

fn with_line(file: &Path, line: u32) -> OsString {
    let mut argument = file.as_os_str().to_owned();
    argument.push(format!(":{line}"));

    argument
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use trunk_git::test_repo::fixture;

    use super::Settings;

    fn arguments_of(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect()
    }

    macro_rules! choice_cases {
        ($($name:ident: $settings:expr => $chosen:expr,)*) => {$(
            #[test]
            fn $name() {
                let command = $settings.chosen().command(Path::new("/w/a.txt"), None);

                assert_eq!(arguments_of(&command)[2], $chosen);
            }
        )*};
    }

    choice_cases! {
        git_editor_comes_before_every_other_setting: Settings {
            git_editor: Some("ed".into()),
            core_editor: Some("nano".into()),
            visual: Some("emacs".into()),
            editor: Some("vim".into()),
        } => "ed",
        core_editor_comes_before_the_environment: Settings {
            core_editor: Some("nano".into()),
            visual: Some("emacs".into()),
            editor: Some("vim".into()),
            ..Settings::default()
        } => "nano",
        visual_comes_before_editor: Settings {
            visual: Some("emacs".into()),
            editor: Some("vim".into()),
            ..Settings::default()
        } => "emacs",
        editor_is_the_last_setting_read: Settings {
            editor: Some("vim".into()),
            ..Settings::default()
        } => "vim",
        vi_opens_when_nothing_names_an_editor: Settings::default() => "vi",
    }

    macro_rules! line_cases {
        ($($name:ident: $editor:expr, $line:expr => $after_name:expr,)*) => {$(
            #[test]
            fn $name() {
                let settings = Settings { editor: Some($editor.into()), ..Settings::default() };

                let command = settings.chosen().command(Path::new("/w/a.txt"), $line);

                assert_eq!(arguments_of(&command)[3..], $after_name);
            }
        )*};
    }

    line_cases! {
        vim_takes_the_line_as_a_plus_before_the_file: "vim", Some(12) => ["+12", "/w/a.txt"],
        neovim_takes_the_line_as_a_plus: "nvim", Some(12) => ["+12", "/w/a.txt"],
        vi_takes_the_line_as_a_plus: "vi", Some(12) => ["+12", "/w/a.txt"],
        emacs_takes_the_line_as_a_plus: "emacs -nw", Some(12) => ["+12", "/w/a.txt"],
        emacsclient_takes_the_line_as_a_plus: "emacsclient -t", Some(12) => ["+12", "/w/a.txt"],
        nano_takes_the_line_as_a_plus: "nano", Some(12) => ["+12", "/w/a.txt"],
        pico_takes_the_line_as_a_plus: "pico", Some(12) => ["+12", "/w/a.txt"],
        micro_takes_the_line_as_a_plus: "micro", Some(12) => ["+12", "/w/a.txt"],
        kakoune_takes_the_line_as_a_plus: "kak", Some(12) => ["+12", "/w/a.txt"],
        helix_takes_the_line_after_the_file: "hx", Some(12) => ["/w/a.txt:12"],
        vs_code_takes_the_line_after_the_file_it_goes_to: "code --wait", Some(12) => ["--goto", "/w/a.txt:12"],
        cursor_takes_the_line_as_vs_code_does: "cursor --wait", Some(12) => ["--goto", "/w/a.txt:12"],
        an_editor_named_by_its_path_is_known_by_its_name: "/opt/bin/nvim -u NONE", Some(12) => ["+12", "/w/a.txt"],
        an_editor_outside_the_table_opens_the_file_alone: "subl -w", Some(12) => ["/w/a.txt"],
        no_line_opens_the_file_alone: "vim", None => ["/w/a.txt"],
    }

    #[test]
    fn the_editor_runs_through_the_shell_as_git_runs_it() {
        let settings = Settings {
            editor: Some("vim -f".into()),
            ..Settings::default()
        };

        let command = settings.chosen().command(Path::new("/w/a.txt"), None);

        assert_eq!(
            (command.get_program(), arguments_of(&command)),
            (
                "/bin/sh".as_ref(),
                vec![
                    "-c".to_owned(),
                    "vim -f \"$@\"".to_owned(),
                    "vim -f".to_owned(),
                    "/w/a.txt".to_owned()
                ]
            )
        );
    }

    #[test]
    fn the_editor_receives_a_path_the_shell_would_read_as_one_argument_untouched() {
        let (dir, _repo) = fixture();
        let out = dir.path().join("out");
        let file = dir.path().join("a b $HOME 'q' \"d\".txt");
        let settings = Settings {
            editor: Some(format!("printf '%s|' >'{}'", out.display())),
            ..Settings::default()
        };

        let status = settings.chosen().command(&file, None).status().unwrap();

        assert_eq!(
            (status.success(), std::fs::read_to_string(&out).unwrap()),
            (true, format!("{}|", file.display()))
        );
    }

    #[test]
    fn a_configuration_that_will_not_parse_is_its_error_rather_than_no_core_editor() {
        let (_dir, repo) = fixture();
        std::fs::write(repo.path().join("config"), "[core\n").unwrap();

        let settings = Settings::read(&repo, |_| None);

        assert!(
            matches!(&settings, Err(error) if error.class() == git2::ErrorClass::Config),
            "{settings:?}"
        );
    }

    #[test]
    fn a_core_editor_that_is_not_utf8_is_its_error_rather_than_no_core_editor() {
        let (_dir, repo) = fixture();
        std::fs::write(repo.path().join("config"), b"[core]\n\teditor = \xff\n").unwrap();

        let settings = Settings::read(&repo, |_| None);

        assert!(settings.is_err(), "{settings:?}");
    }

    #[test]
    fn no_core_editor_in_the_configuration_leaves_it_unset() {
        let (_dir, repo) = fixture();

        let settings = Settings::read(&repo, |_| None).unwrap();

        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn the_editor_setting_in_the_repository_is_core_editor_and_the_rest_come_from_the_environment()
    {
        let (_dir, repo) = fixture();
        repo.config()
            .unwrap()
            .set_str("core.editor", "nano")
            .unwrap();
        let environment = |name: &str| Some(format!("{name} value"));

        let settings = Settings::read(&repo, environment).unwrap();

        assert_eq!(
            settings,
            Settings {
                git_editor: Some("GIT_EDITOR value".into()),
                core_editor: Some("nano".into()),
                visual: Some("VISUAL value".into()),
                editor: Some("EDITOR value".into()),
            }
        );
    }
}
