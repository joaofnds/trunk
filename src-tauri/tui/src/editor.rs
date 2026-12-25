//! The editor git would open, and the command that opens a file in it at a line.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use git2::{ErrorCode, Repository};

/// Where git looks for the editor, in the order it looks (git-var(1)).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Settings {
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
    pub(crate) fn read(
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
    pub(crate) fn chosen(self) -> Program {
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
pub(crate) struct Program(String);

impl Program {
    /// The command that opens `file` in this editor, at `line` where the editor is known
    /// to take one. It runs as git runs an editor, through `/bin/sh` rather than whichever
    /// `sh` comes first on the path, so a setting with arguments works and the file stays
    /// one argument.
    #[must_use]
    pub(crate) fn command(&self, file: &Path, line: Option<u32>) -> Command {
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
mod tests;
