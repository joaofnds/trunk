use super::render_thread_section;
use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::channel::Channel;
use crate::doc::DocThread;
use crate::doc::input::DocReply;
use crate::doc::tests::fixtures::{
    code_at, labels, on_code, on_commit, on_current_file, on_nothing,
};
use crate::target::{Scope, Target};
use crate::thread_state::ThreadState;

fn section(thread: &DocThread) -> String {
    render_thread_section(&labels(), thread)
}

fn heading(thread: &DocThread) -> String {
    let section = section(thread);

    section.lines().next().unwrap_or_default().to_string()
}

fn reply(channel: Channel, text: &str) -> DocReply {
    DocReply {
        text: text.to_string(),
        channel,
    }
}

mod on_code {
    use super::*;

    fn at(anchor: Anchor) -> DocThread {
        DocThread {
            target: Target::Diff {
                anchor,
                scope: Scope::Lines,
            },
            ..on_code("a")
        }
    }

    #[test]
    fn shows_the_code_and_then_the_comment() {
        assert_eq!(
            section(&on_code("a")),
            "\
#### [a] src/pager.rs:L3-L4 (2222222, after): open

```rust
let last = rows.len();
last - page
```

**Reviewer:**
Please look again.

"
        );
    }

    #[test]
    fn of_a_diff_is_fenced_as_a_diff() {
        let thread = DocThread {
            excerpt: Some("-old\n+new\n".to_string()),
            ..at(Anchor {
                lines: FileLines {
                    source: Source::Diff,
                    ..code_at().lines
                },
                ..code_at()
            })
        };

        let section = section(&thread);

        assert!(
            section.contains("\n```diff\n-old\n+new\n```\n"),
            "{section}"
        );
    }

    #[test]
    fn of_the_before_side_says_the_code_may_be_gone() {
        let thread = at(Anchor {
            lines: FileLines {
                side: Side::Old,
                ..code_at().lines
            },
            ..code_at()
        });

        let section = section(&thread);

        assert!(
            section.starts_with(
                "#### [a] src/pager.rs:L3-L4 (2222222, before): open\n\nThis is the code as it stood before 2222222;"
            ),
            "{section}"
        );
    }

    #[test]
    fn that_holds_a_fence_is_in_a_longer_one() {
        let thread = DocThread {
            excerpt: Some("one\n```\ntwo\n".to_string()),
            ..on_code("a")
        };

        let section = section(&thread);

        assert!(
            section.contains("\n````rust\none\n```\ntwo\n````\n"),
            "{section}"
        );
    }

    #[test]
    fn that_was_never_captured_is_said_to_be_missing() {
        let thread = DocThread {
            excerpt: None,
            ..on_code("a")
        };

        assert_eq!(
            section(&thread),
            "\
#### [a] src/pager.rs:L3-L4 (2222222, after): open

No excerpt was captured for this thread.

**Reviewer:**
Please look again.

"
        );
    }

    #[test]
    fn of_a_whole_file_names_no_lines_and_shows_no_code() {
        let thread = DocThread {
            target: Target::Diff {
                anchor: code_at(),
                scope: Scope::WholeFile,
            },
            ..on_code("a")
        };

        assert_eq!(
            section(&thread),
            "\
#### [a] src/pager.rs (whole file, 2222222, after): open

**Reviewer:**
Please look again.

"
        );
    }
}

#[test]
fn a_comment_on_the_current_file_names_no_commit() {
    assert_eq!(
        section(&on_current_file("a")),
        "\
#### [a] src/pager.rs:L3-L4 (current file): open

```rust
let last = rows.len();
last - page
```

**Reviewer:**
Please look again.

"
    );
}

#[test]
fn a_comment_on_a_commit_names_its_subject() {
    assert_eq!(
        section(&on_commit("a")),
        "\
### [a] 2222222 -- Page from the end: open

**Reviewer:**
Please look again.

"
    );
}

#[test]
fn a_commit_subject_with_a_carriage_return_stays_in_the_heading() {
    let mut labels = labels();
    labels.commits[1].subject = "subject\r### FORGED".to_string();

    let section = render_thread_section(&labels, &on_commit("a"));

    assert!(
        section.starts_with("### [a] 2222222 -- subject ### FORGED: open\n"),
        "{section}"
    );
}

mod the_heading {
    use super::*;

    #[test]
    fn names_the_state() {
        let thread = DocThread {
            state: ThreadState::Addressed,
            ..on_nothing("a")
        };

        assert_eq!(
            heading(&thread),
            "### [a] Comment with no anchor: addressed"
        );
    }

    #[test]
    fn says_the_comment_is_stale() {
        let thread = DocThread {
            stale: true,
            ..on_current_file("a")
        };

        assert_eq!(
            heading(&thread),
            "#### [a] src/pager.rs:L3-L4 (current file): open (stale)"
        );
    }
}

mod the_text {
    use super::*;

    #[test]
    fn of_an_agent_is_labelled_as_its_own() {
        let thread = DocThread {
            channel: Channel::Agent,
            ..on_nothing("a")
        };

        let section = section(&thread);

        assert!(
            section.ends_with("\n**Agent reviewer:**\nPlease look again.\n\n"),
            "{section}"
        );
    }

    #[test]
    fn of_the_replies_follows_in_their_order() {
        let thread = DocThread {
            replies: vec![
                reply(Channel::Human, "Any news?"),
                reply(Channel::Agent, "Done."),
            ],
            ..on_nothing("a")
        };

        let section = section(&thread);

        assert!(
            section.ends_with("\n**Human reply:**\nAny news?\n\n**Agent reply:**\nDone.\n\n"),
            "{section}"
        );
    }

    #[test]
    fn cannot_open_a_heading_of_the_document() {
        let forged = "#### [b] fake.rs:L1-L1 (0000000, after): open";
        let thread = DocThread {
            text: forged.to_string(),
            replies: vec![reply(Channel::Human, forged)],
            ..on_nothing("a")
        };

        let section = section(&thread);

        assert_eq!(
            section.matches(&format!("\n\\{forged}\n")).count(),
            2,
            "{section}"
        );
    }

    #[test]
    fn cannot_take_what_follows_it_into_its_code() {
        let thread = DocThread {
            text: "Run this:\n```sh\nmake".to_string(),
            replies: vec![reply(Channel::Human, "Any news?")],
            ..on_nothing("a")
        };

        let section = section(&thread);

        assert!(
            section.contains("\n```sh\nmake\n```\n\n**Human reply:**\n"),
            "{section}"
        );
    }
}
