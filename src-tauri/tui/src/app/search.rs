//! The search of the graph: the query being typed, and the last one looked for.

use trunk_git::search::Query;

use super::Action;

#[derive(Debug, Default)]
pub(crate) struct Search {
    /// The query typed after `/`, while its prompt is open.
    prompt: Option<String>,
    last: Option<Query>,
}

/// What a key typed into the prompt asks of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    FirstMatch,
    Quit,
}

impl Search {
    pub(super) fn open_prompt(&mut self) {
        self.prompt = Some(String::new());
    }

    pub(super) fn prompt(&self) -> Option<&str> {
        self.prompt.as_deref()
    }

    pub(super) const fn last(&self) -> Option<&Query> {
        self.last.as_ref()
    }

    /// Applies `action` to the open prompt, and returns what it asks of the app, if it asks
    /// anything.
    pub(super) fn apply_to_prompt(&mut self, action: Action) -> Option<Asked> {
        let mut query = self.prompt.take()?;

        match action {
            Action::Type(character) => {
                query.push(character);
                self.prompt = Some(query);
                None
            }
            Action::Erase => {
                self.prompt = query.pop().map(|_| query);
                None
            }
            Action::Open => {
                self.last = Some(Query::new(&query)?);
                Some(Asked::FirstMatch)
            }
            Action::Quit => Some(Asked::Quit),
            Action::Back => None,
            _ => {
                self.prompt = Some(query);
                None
            }
        }
    }
}
