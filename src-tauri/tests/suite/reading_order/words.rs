use proc_macro2::{Spacing, TokenStream, TokenTree};

/// The names and marks of a piece of code in order, with an empty word for each literal, so
/// text that happens to hold a name does not read as a use of it.
pub(super) fn words_of(tokens: TokenStream) -> Vec<String> {
    let mut words = Words::default();
    words.read(tokens);

    words.read
}

#[derive(Default)]
struct Words {
    read: Vec<String>,
    unfinished: bool,
}

impl Words {
    fn read(&mut self, tokens: TokenStream) {
        for token in tokens {
            match token {
                TokenTree::Punct(mark) => self.add_mark(mark.as_char(), mark.spacing()),
                TokenTree::Group(group) => {
                    self.add("(".into());
                    self.read(group.stream());
                    self.add(")".into());
                }
                TokenTree::Literal(_) => self.add(String::new()),
                TokenTree::Ident(name) => self.add(name.to_string()),
            }
        }
    }

    fn add(&mut self, word: String) {
        self.read.push(word);
        self.unfinished = false;
    }

    /// A mark of two characters, such as `::`, arrives as two.
    fn add_mark(&mut self, mark: char, spacing: Spacing) {
        match self.read.last_mut() {
            Some(word) if self.unfinished => word.push(mark),
            _ => self.read.push(mark.into()),
        }
        self.unfinished = spacing == Spacing::Joint;
    }
}
